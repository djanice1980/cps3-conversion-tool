//! Which halfwords of a plain CPS-3 SH-2 program are instructions, from the program alone.
//!
//! Recursive descent from every reference: the vector table, bsr targets, code addresses in literals a reached
//! mov.l loads, pointers to code held anywhere in the image at 4-aligned addresses, and the case labels of switch
//! tables (mova + mov.w @(r0,rn) + braf). Every seed is explored on its own first and dropped when the path from
//! it runs into something that cannot be code: an opcode the SH-2 does not have, a branch in a delay slot, a
//! halfword already known as PC-relative data, or an address outside the code.
//!
//! Data that happens to hold a code-like address makes false seeds, and data can decode as valid instructions for
//! a while. So the work is done twice: a first pass over the whole image shows where the code is (4 KB pages that
//! are mostly reached code and its literals), and the second pass accepts code only inside those regions.
//!
//! Last, the stretches of the code regions nothing refers to are swept from their start (routines no one calls,
//! or called through something this does not see): a stretch that explores cleanly is taken as code.
//!
//! This is a port of tools/sh2map.py of the sf3-widescreen project, made to give the same answer halfword for
//! halfword. Where the Python code depends on an order (a list used as a stack, a dict in insertion order, an
//! explicit sort) the same order is kept here; the sets whose order does not matter are flag arrays indexed by
//! halfword.

use std::collections::{BTreeSet, HashMap, HashSet};

pub const BASE: u32 = 0x0600_0000;
const RTS: u16 = 0x000B;
const RTE: u16 = 0x002B;
/// A swept stretch shorter than this must refer to something to count as code.
const SWEEP_MIN: usize = 8;
const PAGE: u32 = 0x1000;

/// Flags of one halfword in [`Analysis::flags`].
pub const CODE: u8 = 1; // an instruction
pub const LIT: u8 = 2; // PC-relative data a reached instruction reads
pub const TABLE: u8 = 4; // a halfword of a switch table
pub const FLOW: u8 = 8; // an instruction reached from references (set together with CODE; the sweep adds CODE only)
const KNOWN: u8 = CODE | LIT | TABLE;

/// The lowest `bits` bits of v as a signed number.
fn s(v: u32, bits: u32) -> i64 {
    if v & (1 << (bits - 1)) != 0 { v as i64 - (1i64 << bits) } else { v as i64 }
}

/// Is `op` an instruction the SH-2 has?
pub fn valid(op: u16) -> bool {
    let (t, lo4, lo8) = (op >> 12, op & 0xF, op & 0xFF);
    let n = (op >> 8) & 0xF;
    match t {
        0 => {
            matches!(lo4, 4 | 5 | 6 | 7 | 0xC | 0xD | 0xE | 0xF)
                || matches!(op, 0x0008 | 0x0018 | 0x0028 | 0x0009 | 0x0019 | 0x000B | 0x001B | 0x002B)
                || matches!(lo8, 0x29 | 0x0A | 0x1A | 0x2A | 0x02 | 0x12 | 0x22 | 0x03 | 0x23)
        }
        1 | 5 | 6 | 7 | 9 | 0xA | 0xB | 0xD | 0xE => true,
        2 => lo4 != 3,
        3 => !matches!(lo4, 1 | 9),
        4 => {
            lo4 == 0xF
                || matches!(
                    lo8,
                    0x00 | 0x10
                        | 0x20
                        | 0x01
                        | 0x11
                        | 0x21
                        | 0x02
                        | 0x12
                        | 0x22
                        | 0x03
                        | 0x13
                        | 0x23
                        | 0x04
                        | 0x24
                        | 0x05
                        | 0x15
                        | 0x25
                        | 0x06
                        | 0x16
                        | 0x26
                        | 0x07
                        | 0x17
                        | 0x27
                        | 0x08
                        | 0x18
                        | 0x28
                        | 0x09
                        | 0x19
                        | 0x29
                        | 0x0A
                        | 0x1A
                        | 0x2A
                        | 0x0B
                        | 0x1B
                        | 0x2B
                        | 0x0E
                        | 0x1E
                        | 0x2E
                )
        }
        8 => matches!(n, 0 | 1 | 4 | 5 | 8 | 9 | 0xB | 0xD | 0xF),
        0xC => true,
        _ => false,
    }
}

/// Instructions that may not sit in a delay slot.
pub fn is_branch(op: u16) -> bool {
    let t = op >> 12;
    t == 0xA
        || t == 0xB
        || op & 0xF900 == 0x8900
        || op == RTS
        || op == RTE
        || op & 0xF0DF == 0x400B
        || op & 0xF0DF == 0x0003
        || op & 0xFF00 == 0xC300
}

/// Why a seed is explored. The Python tool keeps this as text ("pointer at 0612AB34"); only these kinds and the
/// address of a pointer are ever looked at.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Why {
    Vector,
    Entry,
    Bsr,
    Literal,
    Pointer(u32),
    Switch,
    Sweep,
}

impl Why {
    /// A reference that data can fake: a pointer held in the image, or the sweep.
    fn weak(self) -> bool {
        matches!(self, Why::Pointer(_) | Why::Sweep)
    }
}

/// Why a path cannot be code.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Bad {
    /// an address outside the code
    Outside,
    /// a halfword this same path reads as PC-relative data
    PathData,
    /// a halfword known as PC-relative data (a clash with an earlier seed)
    Data,
    /// not an SH-2 instruction
    NotInstruction,
    /// a branch in a delay slot
    SlotBranch,
    /// a literal of this path is an instruction of this path
    LiteralOnPath,
    /// a literal of this path is an instruction taken earlier (a clash with an earlier seed)
    LiteralOnCode,
    /// a literal outside the image
    LiteralOutside,
}

impl Bad {
    /// Blocked by what an earlier seed claimed (the Python test on the message text).
    fn clash(self) -> bool {
        matches!(self, Bad::Data | Bad::LiteralOnCode)
    }
}

/// What one explored path holds.
#[derive(Default)]
struct Path {
    code: Vec<u32>,          // instruction addresses, each once
    lits: Vec<u32>,          // literal halfwords in the order they were first seen
    bsr: Vec<(u32, u32)>,    // (site, target)
    movl: Vec<(u32, u32)>,   // (site, literal address)
    mova: Vec<(u32, u32)>,   // (site, target)
    comp: Vec<u32>,          // braf / jmp sites
    clash: Vec<(u32, bool)>, // dry runs: (address, true: literal on known code / false: code on known data)
}

struct Flow<'a> {
    data: &'a [u8],
    base: u32,
    end: u32,
    /// None: a plain program. Else one 16-bit mask per halfword: the image is in the stored form of a key-0
    /// security cart (instructions XORed, data plain).
    mask: Option<&'a [u16]>,
    /// A key-0 image that stores the padding between routines plain (see `analyze`).
    plain_pad: bool,
    /// Swept stretches of such an image that start behind something unknown.
    loose: Vec<u32>,
    /// Addresses the caller knows to be code (explored like the reset vector).
    entries: Vec<u32>,
    /// [(lo, hi)] where code may be; None: anywhere from base + 0x400.
    regions: Option<Vec<(u32, u32)>>,
    /// Per halfword: CODE, LIT, TABLE (and FLOW once the flow analysis is done).
    flags: Vec<u8>,
    code_len: usize,
    lit_len: usize,
    table_len: usize,
    /// The highest instruction address taken so far.
    code_max: u32,
    /// switch table address -> (braf site, number of entries)
    tables: HashMap<u32, (u32, usize)>,
    /// braf / jmp sites
    computed: BTreeSet<u32>,
    /// mova site -> target
    mova: HashMap<u32, u32>,
    /// accepted seed -> why
    seed_src: HashMap<u32, Why>,
    /// dropped seed -> why it was tried
    rejected: HashMap<u32, Why>,
    /// instruction (by halfword index) -> the seed whose path took it last
    owner: Vec<u32>,
    /// Seeds not to take (they lost a conflict in an earlier round).
    banned: HashSet<u32>,
    /// Seeds that lost a conflict in this round.
    evict: HashSet<u32>,
    /// Conflicts left undecided.
    conflicts: usize,
    /// Halfwords of 4-aligned words that hold the address of accepted code.
    holders: HashSet<u32>,
    /// Addresses in the code that code refers to as data (mova, literal pointers).
    data_start: HashSet<u32>,
    /// Did the last explored path run into code that was known before?
    joined: bool,
    /// ... by running on into it (not only by a branch that lands in it)?
    fell_in: bool,
    flow_len: usize,
    swept: usize,
    // membership of the path being explored: a halfword belongs to it when its stamp is the current generation
    generation: u32,
    code_stamp: Vec<u32>,
    lit_stamp: Vec<u32>,
}

impl<'a> Flow<'a> {
    fn new(
        data: &'a [u8],
        base: u32,
        regions: Option<Vec<(u32, u32)>>,
        mask: Option<&'a [u16]>,
        plain_pad: bool,
    ) -> Self {
        let n = data.len() / 2;
        // a literal can lie up to 1022 bytes past the last instruction: the stamps cover that too
        let stamps = n + 1024;
        Flow {
            data,
            base,
            end: base + data.len() as u32,
            mask,
            plain_pad,
            loose: Vec::new(),
            entries: Vec::new(),
            regions,
            flags: vec![0; n],
            code_len: 0,
            lit_len: 0,
            table_len: 0,
            code_max: 0,
            tables: HashMap::new(),
            computed: BTreeSet::new(),
            mova: HashMap::new(),
            seed_src: HashMap::new(),
            rejected: HashMap::new(),
            owner: vec![0; n],
            banned: HashSet::new(),
            evict: HashSet::new(),
            conflicts: 0,
            holders: HashSet::new(),
            data_start: HashSet::new(),
            joined: false,
            fell_in: false,
            flow_len: 0,
            swept: 0,
            generation: 0,
            code_stamp: vec![0; stamps],
            lit_stamp: vec![0; stamps],
        }
    }

    /// The halfword index of an even address inside the image.
    #[inline]
    fn idx(&self, a: u32) -> Option<usize> {
        let o = a.wrapping_sub(self.base);
        if o & 1 == 0 && (o as usize) < self.data.len() { Some((o >> 1) as usize) } else { None }
    }

    #[inline]
    fn flag(&self, a: u32) -> u8 {
        match self.idx(a) {
            Some(i) => self.flags[i],
            None => 0,
        }
    }

    #[inline]
    fn is_code(&self, a: u32) -> bool {
        self.flag(a) & CODE != 0
    }

    /// Code, a literal or a switch table.
    #[inline]
    fn known(&self, a: u32) -> bool {
        self.flag(a) & KNOWN != 0
    }

    /// The halfword at a as stored. (Outside the image: 0. The Python tool would stop with an error there.)
    #[inline]
    fn h(&self, a: u32) -> u16 {
        let o = a.wrapping_sub(self.base) as usize;
        match self.data.get(o..o.wrapping_add(2)) {
            Some(b) => u16::from_be_bytes([b[0], b[1]]),
            None => 0,
        }
    }

    #[inline]
    fn l(&self, a: u32) -> u32 {
        let o = a.wrapping_sub(self.base) as usize;
        match self.data.get(o..o.wrapping_add(4)) {
            Some(b) => u32::from_be_bytes([b[0], b[1], b[2], b[3]]),
            None => 0,
        }
    }

    /// The halfword at a as the CPU fetches it for execution.
    #[inline]
    fn op(&self, a: u32) -> u16 {
        let v = self.h(a);
        match self.mask {
            None => v,
            Some(m) => v ^ m.get((a.wrapping_sub(self.base) >> 1) as usize).copied().unwrap_or(0),
        }
    }

    fn in_code(&self, v: u32) -> bool {
        if v & 1 != 0 {
            return false;
        }
        match &self.regions {
            None => self.base + 0x400 <= v && v < self.end,
            Some(r) => r.iter().any(|&(lo, hi)| lo <= v && v < hi),
        }
    }

    // ---- the path being explored ----

    #[inline]
    fn stamp_idx(&self, a: u32) -> Option<usize> {
        let o = a.wrapping_sub(self.base);
        let i = (o >> 1) as usize;
        if o & 1 == 0 && i < self.code_stamp.len() { Some(i) } else { None }
    }

    #[inline]
    fn on_path(&self, a: u32) -> bool {
        matches!(self.stamp_idx(a), Some(i) if self.code_stamp[i] == self.generation)
    }

    #[inline]
    fn lit_on_path(&self, p: &Path, a: u32) -> bool {
        match self.stamp_idx(a) {
            Some(i) => self.lit_stamp[i] == self.generation,
            None => p.lits.contains(&a),
        }
    }

    fn path_code(&mut self, p: &mut Path, a: u32) {
        if let Some(i) = self.stamp_idx(a)
            && self.code_stamp[i] != self.generation
        {
            self.code_stamp[i] = self.generation;
            p.code.push(a);
        }
    }

    fn path_lit(&mut self, p: &mut Path, x: u32) {
        match self.stamp_idx(x) {
            Some(i) => {
                if self.lit_stamp[i] != self.generation {
                    self.lit_stamp[i] = self.generation;
                    p.lits.push(x);
                }
            }
            None => {
                if !p.lits.contains(&x) {
                    p.lits.push(x);
                }
            }
        }
    }

    /// One instruction of the path at a (slot: it sits in a delay slot). Returns its opcode.
    fn take(&mut self, p: &mut Path, a: u32, slot: bool, dry: bool) -> Result<u16, Bad> {
        if !self.in_code(a) {
            return Err(Bad::Outside);
        }
        if self.lit_on_path(p, a) {
            return Err(Bad::PathData);
        }
        if self.flag(a) & (LIT | TABLE) != 0 {
            if !dry {
                return Err(Bad::Data);
            }
            p.clash.push((a, false));
        }
        let op = self.op(a);
        if !valid(op) {
            return Err(Bad::NotInstruction);
        }
        if slot && is_branch(op) {
            return Err(Bad::SlotBranch);
        }
        self.path_code(p, a);
        let t = op >> 12;
        let disp = (op & 0xFF) as u32;
        if t == 0x9 {
            self.path_lit(p, a + 4 + 2 * disp);
        } else if t == 0xD {
            let x = (a & !3) + 4 + 4 * disp;
            self.path_lit(p, x);
            self.path_lit(p, x + 2);
            p.movl.push((a, x));
        } else if op & 0xFF00 == 0xC700 {
            p.mova.push((a, (a & !3) + 4 + 4 * disp));
        }
        Ok(op)
    }

    /// Follow the branches from seed. dry: do not stop at what earlier seeds claimed; list the clashes instead.
    fn explore(&mut self, seed: u32, dry: bool) -> Result<Path, Bad> {
        self.generation += 1;
        self.joined = false;
        self.fell_in = false;
        let mut p = Path::default();
        let mut todo = vec![seed];
        let target = |a: u32, d: i64| (a as i64 + 4 + 2 * d) as u32;
        while let Some(start) = todo.pop() {
            let mut a = start;
            if self.is_code(a) {
                self.joined = true;
            }
            while !self.on_path(a) && !self.is_code(a) {
                let op = self.take(&mut p, a, false, dry)?;
                let t = op >> 12;
                let mut jumped = false;
                if t == 0xA {
                    // bra
                    self.take(&mut p, a + 2, true, dry)?;
                    a = target(a, s((op & 0xFFF) as u32, 12));
                    jumped = true;
                } else if t == 0xB {
                    // bsr
                    self.take(&mut p, a + 2, true, dry)?;
                    p.bsr.push((a, target(a, s((op & 0xFFF) as u32, 12))));
                    a += 4;
                } else if op & 0xFD00 == 0x8900 {
                    // bt bf
                    todo.push(target(a, s((op & 0xFF) as u32, 8)));
                    a += 2;
                } else if op & 0xFD00 == 0x8D00 {
                    // bt/s bf/s
                    self.take(&mut p, a + 2, true, dry)?;
                    todo.push(target(a, s((op & 0xFF) as u32, 8)));
                    a += 4;
                } else if op == RTS || op == RTE {
                    self.take(&mut p, a + 2, true, dry)?;
                    break;
                } else if matches!(op & 0xF0FF, 0x402B | 0x0023) {
                    // jmp braf
                    self.take(&mut p, a + 2, true, dry)?;
                    p.comp.push(a);
                    break;
                } else if matches!(op & 0xF0FF, 0x400B | 0x0003) {
                    // jsr bsrf
                    self.take(&mut p, a + 2, true, dry)?;
                    a += 4;
                } else {
                    a += 2;
                }
                if self.is_code(a) {
                    self.joined = true;
                    if !jumped {
                        self.fell_in = true;
                    }
                }
            }
        }
        for k in 0..p.lits.len() {
            let x = p.lits[k];
            if self.on_path(x) {
                return Err(Bad::LiteralOnPath);
            }
            if self.is_code(x) {
                if !dry {
                    return Err(Bad::LiteralOnCode);
                }
                p.clash.push((x, true));
            }
            if !(self.base <= x && x < self.end) {
                return Err(Bad::LiteralOutside);
            }
        }
        Ok(p)
    }

    /// seed's path is blocked by what an earlier seed claimed. A word of data that happens to hold the address of
    /// a literal pool makes a false seed there: if the blocking path came from a pointer in data or from the
    /// sweep and its first or second instruction is a halfword this path reads as a literal, it loses and the
    /// analysis is run again without it. Anything else is left as it is and counted.
    fn conflict(&mut self, seed: u32) {
        let p = match self.explore(seed, true) {
            Ok(p) => p,
            Err(_) => return,
        };
        let mut other = p.clash.iter().filter(|&&(_, on_code)| !on_code).count();
        let mut owners: Vec<(u32, Vec<u32>)> = Vec::new(); // in the order the owners were first met
        let mut place: HashMap<u32, usize> = HashMap::new();
        for &(x, on_code) in &p.clash {
            if on_code {
                let o = self.idx(x).map(|i| self.owner[i]).unwrap_or(0);
                let k = *place.entry(o).or_insert_with(|| {
                    owners.push((o, Vec::new()));
                    owners.len() - 1
                });
                owners[k].1.push(x);
            }
        }
        for (o, xs) in owners {
            let first = xs.iter().copied().min().unwrap_or(o);
            if self.weak_seed(o) && (p.lits.contains(&o) || first as i64 - o as i64 <= 2) {
                self.evict.insert(o);
            } else {
                other += xs.len();
            }
        }
        if other != 0 {
            self.conflicts += 1;
        }
    }

    fn weak_seed(&self, seed: u32) -> bool {
        self.seed_src.get(&seed).is_some_and(|w| w.weak())
    }

    /// The number of cases, from the bounds check before a switch: mov #n,rx / cmp/hs rx,r0 / bt (or bf).
    fn switch_bound(&self, site: u32) -> Option<u32> {
        for k in 2..14u32 {
            let a = site.wrapping_sub(2 * k);
            let op = self.op(a);
            if op & 0xF00F == 0x3002 && self.is_code(a) {
                // cmp/hs rm,rn
                let m = (op >> 4) & 0xF;
                for q in 1..4u32 {
                    let at = a.wrapping_sub(2 * q);
                    let o2 = self.op(at);
                    if o2 >> 12 == 0xE && (o2 >> 8) & 0xF == m {
                        return if o2 & 0x80 == 0 { Some((o2 & 0xFF) as u32) } else { None };
                    }
                    if o2 >> 12 == 0x9 && (o2 >> 8) & 0xF == m {
                        // mov.w @(disp,PC),rm
                        return Some(self.h(at.wrapping_add(4 + 2 * (o2 & 0xFF) as u32)) as u32);
                    }
                }
                return None;
            }
        }
        None
    }

    /// The case labels of a switch (SHC), these forms:
    ///     mova table,r0 / mov.w @(r0,rm),r0 / braf r0             offsets from the braf + 4
    ///     mova table,r0 / mov.l @(r0,rm),r0 / braf r0             the same with 32-bit offsets
    ///     mov.l #table,rt / mov.w @(r0,rt),rn / add rt,rn / jmp @rn   offsets from the table
    ///     mova table,r0 / mov.w @(r0,rm),rt / add rt,r0 / jmp @r0      offsets from the table
    /// The number of entries comes from the bounds check before it; without one the table ends where the first
    /// case label after it starts, or at the first halfword that is known code. Returns (table, labels, size).
    fn switch_table(&self, site: u32) -> Option<(u32, Vec<u32>, u32)> {
        let op = self.op(site);
        let n = (op >> 8) & 0xF;
        let mut table: Option<u32> = None;
        let mut origin: Option<u32> = None;
        let mut size = 2u32;
        if op & 0xF0FF == 0x0023 {
            let prev = self.op(site.wrapping_sub(2));
            if !matches!(prev & 0xF00F, 0x000D | 0x000E) || (prev >> 8) & 0xF != n {
                return None;
            }
            size = if prev & 0xF == 0xD { 2 } else { 4 };
            for k in 2..6u32 {
                let a = site.wrapping_sub(2 * k);
                if let Some(&t) = self.mova.get(&a) {
                    table = Some(t);
                    break;
                }
            }
            origin = Some(site + 4);
        } else if op & 0xF0FF == 0x402B {
            let (p1, p2) = (self.op(site.wrapping_sub(2)), self.op(site.wrapping_sub(4)));
            if p1 & 0xF00F != 0x300C || (p1 >> 8) & 0xF != n || p2 & 0xF00F != 0x000D {
                return None;
            }
            let t = (p1 >> 4) & 0xF; // add rt,rn
            if n == 0 && (p2 >> 8) & 0xF == t {
                // mova table,r0 / mov.w @(r0,rm),rt / add rt,r0 / jmp @r0
                for k in 3..7u32 {
                    let a = site.wrapping_sub(2 * k);
                    if let Some(&x) = self.mova.get(&a) {
                        table = Some(x);
                        break;
                    }
                }
            } else if (p2 >> 8) & 0xF == n && (p2 >> 4) & 0xF == t {
                // mov.l #table,rt / mov.w @(r0,rt),rn / add rt,rn
                for k in 3..10u32 {
                    let a = site.wrapping_sub(2 * k);
                    let o = self.op(a);
                    if o >> 12 == 0xD && (o >> 8) & 0xF == t && self.is_code(a) {
                        table = Some(self.l((a & !3).wrapping_add(4 + 4 * (o & 0xFF) as u32)));
                        break;
                    }
                }
            }
            origin = table;
        }
        let table = table?;
        if !(self.base <= table && table < self.end - 1) || table & 1 != 0 {
            return None;
        }
        let origin = origin? as i64;
        let count = self.switch_bound(site);
        let mut labels: Vec<u32> = Vec::new();
        let mut a = table;
        let mut first: Option<u32> = None;
        while a < self.end - 3 && labels.len() < 2048 {
            match count {
                Some(c) => {
                    if labels.len() >= c as usize {
                        break;
                    }
                }
                None => {
                    if first.is_some_and(|f| a >= f) || self.is_code(a) {
                        break;
                    }
                }
            }
            let off = if size == 2 { s(self.h(a) as u32, 16) } else { self.l(a) as i32 as i64 };
            let t = origin + off;
            if t < 0 || t > u32::MAX as i64 || !self.in_code(t as u32) {
                if count.is_some() {
                    return None;
                }
                break;
            }
            let t = t as u32;
            labels.push(t);
            if t > table {
                first = Some(match first {
                    None => t,
                    Some(f) => f.min(t),
                });
            }
            a += size;
        }
        if labels.is_empty() { None } else { Some((table, labels, size)) }
    }

    /// Two 4-aligned words in a row at a that are addresses (in this image or in work RAM): a table of pointers.
    /// A word that points at such a table (a table of tables) is not a reference to code, though the addresses
    /// can read as instructions (0614AC34: mov.b r1,@(r0,r6) / bra).
    fn address_table(&self, a: u32) -> bool {
        if a & 3 != 0 || a as u64 + 8 > self.end as u64 {
            return false;
        }
        [self.l(a), self.l(a + 4)]
            .iter()
            .all(|&v| (self.base <= v && v < self.end) || (0x0200_0000..0x0208_0000).contains(&v))
    }

    /// Is the halfword before a known code or its data, a few halfwords of padding between them allowed?
    fn follows_code(&self, seed: u32, mut pads: u32) -> bool {
        let mut a = seed.wrapping_sub(2);
        while pads != 0 && a >= self.base + 0x400 && !self.known(a) && matches!(self.h(a), 0xFFFF | 0x0009 | 0x0000) {
            a -= 2;
            pads -= 1;
        }
        self.known(a)
    }

    /// Explore seed and take its code if the path is clean. Returns the seeds that follow from it.
    fn add(&mut self, seed: u32, why: Why) -> Vec<(u32, Why)> {
        if self.is_code(seed) || self.rejected.contains_key(&seed) || self.banned.contains(&seed) {
            return Vec::new();
        }
        if why.weak() && self.address_table(seed) {
            self.rejected.insert(seed, why);
            return Vec::new();
        }
        let p = match self.explore(seed, false) {
            Ok(p) => p,
            Err(e) => {
                self.rejected.insert(seed, why);
                if e.clash() {
                    self.conflict(seed);
                }
                return Vec::new();
            }
        };
        if why == Why::Sweep && self.mask.is_none() && {
            let weak = p.code.len() < SWEEP_MIN || p.code.iter().all(|&a| self.h(a) < 0x0100);
            // its only tie to known code is a branch that lands in it
            let lands = self.joined && !self.fell_in;
            (weak || lands)
                && !(!p.lits.is_empty()
                    || !p.bsr.is_empty()
                    || !p.mova.is_empty()
                    || self.fell_in
                    || self.follows_code(seed, 8))
        } {
            // a few halfwords that happen to decode, end in something like rts, touch nothing and do not follow
            // code: a table of small numbers reads like that (Red Earth 0611C8C0: 0004 0002 000B 000C, which the
            // game reads as data; its neighbor 0611C9EC is eight such numbers, so a stretch of any length made
            // only of opcodes below 0100 is held to the same test). What follows code is kept: a dead end of a
            // routine (a second return nothing branches to), and the library's shift ladders (shll2 / shll2 /
            // rts, entered through a byte table), which follow each other behind the routine that uses them.
            // With the cipher (mask) data decodes to garbage and this cannot happen.
            // A branch that lands in known code is no evidence either, whatever the length: one 16-bit value in
            // sixteen is a bra, and in a code area its target is an instruction as often as not. Red Earth's
            // test-menu font (0600D000-0600D6BF, 4-bit pixels) has six such stretches, as 0600D052: A461 0016,
            // "bra 0600D918 / mov.l" (the game reads them as pixels: a Custom image with them XORed shows broken
            // letters in the test menu), and the byte table at 060F1558 has one. Running on INTO known code
            // still counts: that is an entry in front of a routine. Rules without this one and with it give the
            // same table for 2nd Impact (the cart reading: none wrong, none missed), New Generation, both JoJo
            // games and both 3rd Strike revisions; only Red Earth's changes, by these seven stretches.
            self.rejected.insert(seed, why);
            return Vec::new();
        }
        if why == Why::Sweep && self.plain_pad {
            // Reading a key-0 image that stores padding plain (Darksoft's Custom files, and the ones this tool
            // writes). Whatever is stored plain in front of a routine nothing refers to, padding or a table,
            // reads as some instruction four times out of five once it is XORed with the mask, and the path then
            // runs on into the real routine. Padding can be told: a stretch does not start on a halfword stored
            // as FFFF, 0000 or nop (an instruction whose stored form happens to be one of these is a 1 in 20,000
            // case). A table in front of a routine cannot be told from the image (requiring the stretch to
            // follow code was tried: it loses thousands of real instructions); such starts are counted in
            // self.loose for the caller to report.
            if (0..4u32).any(|k| {
                let a = seed + 2 * k;
                self.on_path(a) && matches!(self.h(a), 0xFFFF | 0x0000 | 0x0009)
            }) {
                self.rejected.insert(seed, why);
                return Vec::new();
            }
            if !self.follows_code(seed, 64) {
                self.loose.push(seed);
            }
        }
        for &a in &p.code {
            if let Some(i) = self.idx(a) {
                self.owner[i] = seed;
                if self.flags[i] & CODE == 0 {
                    self.flags[i] |= CODE;
                    self.code_len += 1;
                }
                if a > self.code_max {
                    self.code_max = a;
                }
            }
        }
        for &x in &p.lits {
            if let Some(i) = self.idx(x)
                && self.flags[i] & LIT == 0
            {
                self.flags[i] |= LIT;
                self.lit_len += 1;
            }
        }
        self.seed_src.insert(seed, why);
        if let Why::Pointer(x) = why {
            self.holders.insert(x);
            self.holders.insert(x + 2);
        }
        let mut out: Vec<(u32, Why)> = Vec::new();
        for &(_, t) in &p.bsr {
            out.push((t, Why::Bsr));
        }
        for &(_, x) in &p.movl {
            let v = self.l(x);
            if self.in_code(v) {
                out.push((v, Why::Literal));
            }
        }
        for &(a, t) in &p.mova {
            self.mova.insert(a, t);
            self.data_start.insert(t);
        }
        for &a in &p.comp {
            self.computed.insert(a);
            out.extend(self.switch_seeds(a));
        }
        out
    }

    /// The case labels of the switch at a braf / jmp site, as seeds; takes its table as data.
    fn switch_seeds(&mut self, site: u32) -> Vec<(u32, Why)> {
        let Some((table, labels, size)) = self.switch_table(site) else {
            return Vec::new();
        };
        let top = table + size * labels.len() as u32;
        if (table..top).step_by(2).any(|a| self.is_code(a)) {
            return Vec::new();
        }
        self.tables.insert(table, (site, labels.len()));
        for a in (table..top).step_by(2) {
            if let Some(i) = self.idx(a)
                && self.flags[i] & TABLE == 0
            {
                self.flags[i] |= TABLE;
                self.table_len += 1;
            }
        }
        labels.into_iter().map(|t| (t, Why::Switch)).collect()
    }

    /// A switch is looked at when the path holding its braf / jmp is taken. If that path started in the middle (a
    /// branch target or a pointer after the mova, or after the bounds check), the instructions before it were
    /// not known yet and the table was not found. Look again now.
    fn retry_switches(&mut self) -> Vec<(u32, Why)> {
        let done: HashSet<u32> = self.tables.values().map(|&(site, _)| site).collect();
        let sites: Vec<u32> = self.computed.iter().copied().filter(|x| !done.contains(x)).collect();
        let mut out = Vec::new();
        for site in sites {
            out.extend(self.switch_seeds(site));
        }
        out
    }

    /// The seeds are taken from the END of the list, and what follows from one is tried before the rest.
    fn run_seeds(&mut self, seeds: Vec<(u32, Why)>) {
        let mut todo = seeds;
        while let Some((seed, why)) = todo.pop() {
            let more = self.add(seed, why);
            todo.extend(more);
        }
    }

    fn vectors(&self) -> Vec<(u32, Why)> {
        (0..256u32).map(|i| self.l(self.base + 4 * i)).filter(|&v| self.in_code(v)).map(|v| (v, Why::Vector)).collect()
    }

    fn pointer_seeds(&self) -> Vec<(u32, Why)> {
        let mut out = Vec::new();
        let top = self.base >> 24;
        let mut a = self.base;
        while a < self.end {
            let v = self.l(a);
            if v >> 24 == top
                && !self.is_code(v)
                && !self.rejected.contains_key(&v)
                && !self.is_code(a)
                && !self.is_code(a + 2)
                && self.in_code(v)
            {
                out.push((v, Why::Pointer(a)));
            }
            a += 4;
        }
        out
    }

    fn run(&mut self) {
        let mut seeds = self.vectors();
        seeds.extend(self.entries.iter().map(|&a| (a, Why::Entry)));
        self.run_seeds(seeds);
        loop {
            let n = self.code_len;
            let seeds = self.pointer_seeds();
            self.run_seeds(seeds);
            let seeds = self.retry_switches();
            self.run_seeds(seeds);
            if self.code_len == n {
                break;
            }
        }
    }

    /// Explore what nothing refers to: in each region, every stretch that is neither code nor known data, from
    /// its start. A stretch that code refers to as data (a mova target, the target of a literal that is not
    /// code, a word holding a code address) is left alone up to the next known halfword. Returns the number of
    /// entries taken.
    fn sweep(&mut self) -> usize {
        let more: Vec<u32> = self
            .rejected
            .iter()
            .filter(|&(&sd, &why)| why == Why::Literal && self.in_code(sd))
            .map(|(&sd, _)| sd)
            .collect();
        self.data_start.extend(more);
        let holders: HashSet<u32> = self.holders.iter().copied().filter(|&a| !self.is_code(a)).collect();
        let regions = self.regions.clone().unwrap_or_default();
        let mut taken = 0;
        for (lo, hi) in regions {
            let mut a = lo;
            while a < hi {
                if self.known(a) {
                    a += 2;
                    continue;
                }
                if self.data_start.contains(&a) || holders.contains(&a) {
                    while a < hi && !self.known(a) {
                        a += 2; // a data table: its length is not known
                    }
                    continue;
                }
                let n = self.code_len;
                self.rejected.remove(&a);
                self.run_seeds(vec![(a, Why::Sweep)]);
                if self.code_len > n && self.is_code(a) {
                    taken += 1;
                    let seeds = self.retry_switches();
                    self.run_seeds(seeds);
                }
                a += 2;
            }
        }
        taken
    }
}

/// [(lo, hi)]: runs of pages that are mostly reached code and its literals, each widened over the reached code
/// that continues past its first and last page.
fn code_regions(flow: &Flow) -> Vec<(u32, u32)> {
    const JOIN: i64 = 1024;
    let srt: Vec<u32> = flow
        .flags
        .iter()
        .enumerate()
        .filter(|&(_, &f)| f & KNOWN != 0)
        .map(|(i, _)| flow.base + 2 * i as u32)
        .collect();
    // pages with at least dense (0.5) * page / 2 known halfwords, in ascending order
    let mut pages: Vec<u32> = Vec::new();
    let mut k = 0;
    while k < srt.len() {
        let page = srt[k] / PAGE;
        let mut j = k;
        while j < srt.len() && srt[j] / PAGE == page {
            j += 1;
        }
        if 4 * (j - k) >= PAGE as usize {
            pages.push(page);
        }
        k = j;
    }
    let mut regions: Vec<(u32, u32)> = Vec::new();
    for p in pages {
        match regions.last_mut() {
            Some(last) if last.1 == p * PAGE => last.1 = (p + 1) * PAGE,
            _ => regions.push((p * PAGE, (p + 1) * PAGE)),
        }
    }
    let mut out: Vec<(u32, u32)> = Vec::new();
    for (lo, hi) in regions {
        let (mut lo, mut hi) = (lo, hi);
        let mut i = srt.partition_point(|&x| x < hi);
        while i < srt.len() && srt[i] as i64 - hi as i64 <= JOIN {
            hi = srt[i] + 2;
            i += 1;
        }
        let mut i = srt.partition_point(|&x| x < lo) as i64 - 1;
        while i >= 0 && lo as i64 - (srt[i as usize] as i64 + 2) <= JOIN {
            lo = srt[i as usize];
            i -= 1;
        }
        lo = lo.max(flow.base + 0x400);
        match out.last_mut() {
            Some(last) if lo <= last.1 => last.1 = hi.max(last.1),
            _ => out.push((lo, hi)),
        }
    }
    out
}

/// Code the references do not reach can continue past a region's end (a run of routines nothing visible calls):
/// from each region's end, explore the next halfwords as code, as the sweep does, and move the end over every
/// stretch that explores cleanly, until `slack` bytes in a row do not.
fn extend_regions(
    data: &[u8],
    base: u32,
    regions: &[(u32, u32)],
    log: &mut dyn FnMut(&str),
    mask: Option<&[u16]>,
    plain_pad: bool,
) -> Vec<(u32, u32)> {
    const SLACK: u32 = 32;
    const REACH: u32 = 0x10000;
    let image_end = base + data.len() as u32;
    let mut out: Vec<(u32, u32)> = Vec::new();
    for (k, &(lo, first_hi)) in regions.iter().enumerate() {
        let mut hi = first_hi;
        let next = if k + 1 < regions.len() { regions[k + 1].0 } else { image_end };
        let limit = next.min(hi + REACH);
        loop {
            let mut rs: Vec<(u32, u32)> = regions.iter().copied().filter(|r| r.0 != lo).collect();
            rs.push((lo, limit));
            let mut f = Flow::new(data, base, Some(rs), mask, plain_pad);
            let (mut a, mut end, mut miss) = (hi, hi, 0u32);
            while a < limit && miss < SLACK {
                if f.known(a) {
                    end = a + 2;
                    a += 2;
                    miss = 0;
                    continue;
                }
                let n = f.code_len;
                f.rejected.remove(&a);
                f.run_seeds(vec![(a, Why::Sweep)]);
                if f.code_len > n && f.is_code(a) {
                    miss = 0;
                    // the highest of: end, x + 2 for every instruction x >= hi, x + 2 for every literal x in
                    // hi .. limit
                    if f.code_max >= hi {
                        end = end.max(f.code_max + 2);
                    }
                    let mut x = limit;
                    while x > hi {
                        x -= 2;
                        if f.flag(x) & LIT != 0 {
                            end = end.max(x + 2);
                            break;
                        }
                    }
                } else {
                    miss += 2;
                }
                a += 2;
            }
            if end == hi {
                break;
            }
            log(&format!("region end {:08X} moved to {:08X} (unreferenced code continues)", hi, end.min(limit)));
            hi = end.min(limit);
            if hi >= limit {
                break;
            }
        }
        match out.last_mut() {
            Some(last) if lo <= last.1 => last.1 = hi.max(last.1),
            _ => out.push((lo, hi)),
        }
    }
    out
}

/// A run of routines nothing visible refers to can be longer than a page and start behind a literal pool: the
/// code area then falls into two regions with those routines in the gap, where the sweep never looks (JoJo HFTF
/// 990927: 33 routines in 0602501A-06026B76). Each gap between two regions is explored as the sweep would; if at
/// least half of it comes out as code and the data that code reads, the two regions are joined. A gap that holds
/// data gives only a few short false paths and stays a gap.
fn bridge_gaps(
    data: &[u8],
    base: u32,
    regions: &[(u32, u32)],
    log: &mut dyn FnMut(&str),
    mask: Option<&[u16]>,
    plain_pad: bool,
) -> Vec<(u32, u32)> {
    let Some(&first) = regions.first() else {
        return Vec::new();
    };
    let mut out = vec![first];
    for &(lo2, hi2) in &regions[1..] {
        let (lo1, hi1) = *out.last().unwrap_or(&first);
        let mut rs = regions.to_vec();
        rs.push((hi1, lo2));
        let mut f = Flow::new(data, base, Some(rs), mask, plain_pad);
        let mut a = hi1;
        while a < lo2 {
            if !f.known(a) {
                f.rejected.remove(&a);
                f.run_seeds(vec![(a, Why::Sweep)]);
            }
            a += 2;
        }
        let known = (hi1..lo2).step_by(2).filter(|&x| f.known(x)).count() as u64;
        let gap = lo2.saturating_sub(hi1) as u64;
        if 4 * known >= gap {
            // known >= dense (0.5) * gap / 2
            log(&format!(
                "gap {:08X}-{:08X} is code ({} of {} halfwords explore as code and its data): regions joined",
                hi1,
                lo2,
                known,
                gap / 2
            ));
            if let Some(last) = out.last_mut() {
                *last = (lo1, hi2);
            }
        } else {
            out.push((lo2, hi2));
        }
    }
    out
}

/// The flow analysis (and the sweep), run again without each seed that turned out to sit on a literal. A seed
/// stays dropped only if accepted code then really reads its first or second halfword as a literal; otherwise it
/// is put back and never dropped again.
#[allow(clippy::too_many_arguments)]
fn run_flow<'a>(
    data: &'a [u8],
    base: u32,
    regions: Option<&[(u32, u32)]>,
    log: &mut dyn FnMut(&str),
    name: &str,
    sweep: bool,
    mask: Option<&'a [u16]>,
    plain_pad: bool,
    entries: &[u32],
) -> Flow<'a> {
    let mut banned: HashSet<u32> = HashSet::new();
    let mut protected: HashSet<u32> = HashSet::new();
    let mut round = 0;
    let f = loop {
        round += 1;
        let mut f = Flow::new(data, base, regions.map(|r| r.to_vec()), mask, plain_pad);
        f.entries = entries.to_vec();
        f.banned = banned.clone();
        f.run();
        for x in f.flags.iter_mut() {
            if *x & CODE != 0 {
                *x |= FLOW;
            }
        }
        f.flow_len = f.code_len;
        f.swept = if sweep { f.sweep() } else { 0 };
        let new: Vec<u32> = f.evict.iter().copied().filter(|o| !banned.contains(o) && !protected.contains(o)).collect();
        if !new.is_empty() {
            banned.extend(new);
            if round == 60 {
                break f;
            }
            continue;
        }
        let data_hw = |a: u32| f.flag(a) & (LIT | TABLE) != 0;
        let unjust: Vec<u32> =
            banned.iter().copied().filter(|&o| !(data_hw(o) || data_hw(o.wrapping_add(2)))).collect();
        if unjust.is_empty() || round == 60 {
            if !unjust.is_empty() {
                for o in &unjust {
                    banned.remove(o);
                }
                protected.extend(unjust);
            }
            break f;
        }
        for o in &unjust {
            banned.remove(o);
        }
        protected.extend(unjust);
    };
    if !banned.is_empty() {
        let mut list: Vec<u32> = banned.iter().copied().collect();
        list.sort_unstable();
        let first: Vec<String> = list.iter().take(12).map(|x| format!("{x:08X}")).collect();
        log(&format!("{}: {} false seed(s) on a literal dropped: {}", name, banned.len(), first.join(", ")));
    }
    f
}

/// What the analysis of one image found.
pub struct Analysis {
    /// Per halfword from `base` on: [`CODE`], [`LIT`], [`TABLE`], [`FLOW`].
    pub flags: Vec<u8>,
    /// The code area, [(first address, address behind the last)].
    pub regions: Vec<(u32, u32)>,
    /// Swept stretches of a key-0 image with plain padding that start behind something unknown.
    pub loose: Vec<u32>,
    /// A key-0 image that stores the padding between routines plain (always false for a plain program).
    pub plain_pad: bool,
}

/// mask: None for a plain program. For an image in the stored form of a key-0 security cart (an official 2nd
/// Impact dump, a Darksoft Custom SH2 file), the 16-bit mask of every halfword (`crypt::mask_table`): a halfword
/// is then XORed with its mask when it is followed as an instruction and read as it is when it is data, which is
/// what that cart's CPU does. Nothing but the image itself says which halfwords are instructions.
///
/// entries: addresses known to be code that nothing in the image refers to in a way this can see (a routine
/// reached only through an address computed at run time); they are followed like the reset vector.
///
/// log gets the lines the Python tool prints.
pub fn analyze(
    data: &[u8],
    base: u32,
    log: &mut dyn FnMut(&str),
    mask: Option<&[u16]>,
    entries: &[u32],
) -> Result<Analysis, String> {
    if data.len() < 0x1000 || !data.len().is_multiple_of(4) || data.len() > 0x0100_0000 {
        return Err(format!(
            "{} bytes: not a program image (a multiple of 4 bytes, 4 KB to 16 MB, is expected)",
            data.len()
        ));
    }
    if let Some(m) = mask
        && m.len() != data.len() / 2
    {
        return Err("the mask table does not fit the image".to_string());
    }
    let list = |regions: &[(u32, u32)]| {
        regions.iter().map(|&(lo, hi)| format!("{lo:08X}-{hi:08X}")).collect::<Vec<_>>().join(", ")
    };
    let (regions, plain_pad) = {
        let first = run_flow(data, base, None, log, "first pass", false, mask, false, entries);
        let regions = code_regions(&first);
        log(&format!("first pass: {} instructions; code regions: {}", first.code_len, list(&regions)));
        let mut plain_pad = false;
        if let Some(m) = mask {
            // How does this key-0 image store the padding between routines? Capcom's own (2nd Impact) XORs it
            // like an instruction; Darksoft's Custom files and this tool leave it plain. Count, among the
            // halfwords of the code area the references do not reach, the ones that are FFFF / 0000 / nop as
            // stored and the ones that are so once XORed.
            let pad = |v: u16| matches!(v, 0xFFFF | 0x0000 | 0x0009);
            let (mut raw, mut dec) = (0u64, 0u64);
            for &(lo, hi) in &regions {
                for a in (lo..hi).step_by(2) {
                    if !first.known(a) {
                        let v = first.h(a);
                        raw += pad(v) as u64;
                        dec += pad(v ^ m.get(((a - base) >> 1) as usize).copied().unwrap_or(0)) as u64;
                    }
                }
            }
            plain_pad = raw > dec;
            log(&format!(
                "padding in the code area: {} halfwords stored plain, {} stored XORed: {}",
                raw,
                dec,
                if plain_pad {
                    "padding is stored plain"
                } else {
                    "padding is stored XORed, as in Capcom's 2nd Impact"
                }
            ));
        }
        (regions, plain_pad)
    };
    if regions.is_empty() {
        return Err("no code was found in this image (no page of it is mostly instructions reached from its vectors)"
            .to_string());
    }
    let regions = extend_regions(data, base, &regions, log, mask, plain_pad);
    let regions = bridge_gaps(data, base, &regions, log, mask, plain_pad);
    let f = run_flow(data, base, Some(&regions), log, "second pass", true, mask, plain_pad, entries);
    log(&format!(
        "second pass: {} instructions, {} literal halfwords, {} switch tables ({} halfwords), {} seeds dropped, {} conflicts left",
        f.flow_len,
        f.lit_len,
        f.tables.len(),
        f.table_len,
        f.rejected.len(),
        f.conflicts
    ));
    log(&format!("sweep: {} entries, {} more instructions", f.swept, f.code_len - f.flow_len));
    Ok(Analysis { flags: f.flags, regions, loose: f.loose, plain_pad })
}

#[cfg(test)]
mod tests {
    use super::*;
    use sha2::{Digest, Sha256};

    fn hash(f: impl Fn(u16) -> bool) -> (usize, String) {
        let table: Vec<u8> = (0..=0xFFFFu16).map(|op| f(op) as u8).collect();
        let n = table.iter().filter(|&&x| x != 0).count();
        (n, Sha256::digest(&table).iter().map(|b| format!("{b:02x}")).collect())
    }

    /// The opcode tables are those of tools/sh2map.py (count and SHA-256 of its 65536-entry VALID table, and of
    /// is_branch over every opcode).
    #[test]
    fn opcode_tables_match_the_python_tool() {
        assert_eq!(
            hash(valid),
            (53752, "a427aeffb2b409ce838e1700a579dda0df0626dd1885a0844bcbde624216fbba".to_string())
        );
        assert_eq!(
            hash(is_branch),
            (9538, "029123e7a24ff123e4253243b2f8c4fef5cbc5407028c00123123c6431f3ca11".to_string())
        );
    }

    #[test]
    fn sign_extension() {
        assert_eq!(s(0x7FF, 12), 0x7FF);
        assert_eq!(s(0x800, 12), -2048);
        assert_eq!(s(0xFF, 8), -1);
        assert_eq!(s(0x8000, 16), -32768);
    }

    #[test]
    fn an_image_that_is_no_program_is_an_error_not_a_panic() {
        let mut lines = Vec::new();
        let r = analyze(&vec![0xFFu8; 0x10000], BASE, &mut |l: &str| lines.push(l.to_string()), None, &[]);
        assert!(r.is_err());
        assert!(analyze(&[0u8; 6], BASE, &mut |_: &str| {}, None, &[]).is_err());
    }
}
