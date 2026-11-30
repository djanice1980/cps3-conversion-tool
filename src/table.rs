//! The commands of cps3table: `table`, `convert` and `check` (port of tools/cps3table.py of the sf3-widescreen
//! project). Every command takes its arguments as a struct and a `log` that gets the report line by line, so
//! the command line and the GUI run the same code.

use crate::crypt::mask_table;
use crate::darksoft;
use crate::sh2map::{self, BASE, CODE, FLOW, LIT, TABLE};
use crate::widescreen::{Run, identify, lay_patch, widescreen};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;
use std::io::Read;
use std::path::{Path, PathBuf};

/// Gets the report, one line per call (no line ends).
pub type Log<'a> = &'a mut dyn FnMut(&str);

pub struct Game {
    pub name: &'static str,
    pub title: &'static str,
    /// The keys MAME's driver lists (cps3.cpp); None: key 0, data stored plain.
    pub key: Option<(u32, u32)>,
}

pub const GAMES: [Game; 7] = [
    Game { name: "sfiii2", title: "Street Fighter III 2nd Impact", key: None },
    Game { name: "sfiii", title: "Street Fighter III New Generation", key: Some((0xB5FE053E, 0xFC03925A)) },
    Game { name: "sfiii3", title: "Street Fighter III 3rd Strike", key: Some((0xA55432B4, 0x0C129981)) },
    Game { name: "jojo", title: "JoJo's Venture", key: Some((0x02203EE3, 0x01301972)) },
    Game { name: "jojoba", title: "JoJo's Bizarre Adventure (HFTF)", key: Some((0x23323EE3, 0x03021972)) },
    Game { name: "redearth", title: "Red Earth / Warzard", key: Some((0x9E300AB1, 0xA175B82C)) },
    Game { name: "warzard", title: "Red Earth / Warzard", key: Some((0x9E300AB1, 0xA175B82C)) },
];

pub fn game(name: &str) -> Option<&'static Game> {
    GAMES.iter().find(|g| g.name == name)
}

/// What fills the gaps between routines: nothing, zero, nop.
fn is_pad(v: u16) -> bool {
    matches!(v, 0xFFFF | 0x0000 | 0x0009)
}

/// How a program image is stored.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Key {
    /// Not encrypted at all (a Standard SH2 image).
    Plain,
    /// The key-0 form: instructions XORed with the key-0 mask, data plain (a Custom SH2 image, 2nd Impact).
    Zero,
    /// XORed whole with a game key.
    Game(u32, u32),
}

pub(crate) fn be16(bytes: &[u8]) -> Vec<u16> {
    bytes.as_chunks::<2>().0.iter().map(|b| u16::from_be_bytes(*b)).collect()
}

pub(crate) fn bytes_of(words: &[u16]) -> Vec<u8> {
    let mut out = Vec::with_capacity(words.len() * 2);
    for w in words {
        out.extend_from_slice(&w.to_be_bytes());
    }
    out
}

pub(crate) fn sha256_hex(data: &[u8]) -> String {
    Sha256::digest(data).iter().map(|b| format!("{b:02x}")).collect()
}

pub(crate) fn read_file(path: &str) -> Result<Vec<u8>, String> {
    std::fs::read(path).map_err(|e| format!("{path}: {e}"))
}

fn write_file(path: &Path, bytes: &[u8]) -> Result<(), String> {
    std::fs::write(path, bytes).map_err(|e| format!("{}: {e}", path.display()))
}

// ---------------------------------------------------------------------------------------------------------------
// MAME sets

/// The files of a MAME set, a folder or a .zip, by their name without folders.
pub struct SetFiles {
    /// (name, where it is), in the order the names were first met; a name met again replaces the earlier one.
    names: Vec<(String, Source)>,
    zip: Option<zip::ZipArchive<std::fs::File>>,
}

enum Source {
    File(PathBuf),
    Zip(usize),
}

impl SetFiles {
    /// None: the path is neither a folder nor a .zip.
    pub fn open(path: &str) -> Option<SetFiles> {
        let p = Path::new(path);
        let mut names: Vec<(String, Source)> = Vec::new();
        let mut put = |name: String, src: Source| match names.iter_mut().find(|(n, _)| *n == name) {
            Some(slot) => slot.1 = src,
            None => names.push((name, src)),
        };
        if p.is_dir() {
            for e in std::fs::read_dir(p).ok()?.flatten() {
                put(e.file_name().to_string_lossy().into_owned(), Source::File(e.path()));
            }
            return Some(SetFiles { names, zip: None });
        }
        let file = std::fs::File::open(p).ok()?;
        let mut zip = zip::ZipArchive::new(file).ok()?;
        for i in 0..zip.len() {
            let Ok(entry) = zip.by_index_raw(i) else { continue };
            let full = match entry.name() {
                Ok(name) => name.into_owned(),
                Err(_) => String::from_utf8_lossy(entry.name_raw()).into_owned(),
            };
            let base = full.rsplit('/').next().unwrap_or("").to_string();
            put(base, Source::Zip(i));
        }
        Some(SetFiles { names, zip: Some(zip) })
    }

    pub fn names(&self) -> Vec<String> {
        self.names.iter().map(|(n, _)| n.clone()).collect()
    }

    pub fn get(&mut self, name: &str) -> Result<Vec<u8>, String> {
        let Some((_, src)) = self.names.iter().find(|(n, _)| n == name) else {
            return Err(format!("{name}: no such file in the set"));
        };
        match src {
            Source::File(p) => std::fs::read(p).map_err(|e| format!("{}: {e}", p.display())),
            Source::Zip(i) => {
                let zip = self.zip.as_mut().ok_or_else(|| "the set is not open".to_string())?;
                let mut entry = zip.by_index(*i).map_err(|e| format!("{name}: {e}"))?;
                let mut out = Vec::new();
                entry.read_to_end(&mut out).map_err(|e| format!("{name}: {e}"))?;
                Ok(out)
            }
        }
    }
}

/// A program chip name: `<game>-simm<1-2>.<0-3>`; merged sets add a revision, as in "sfiii3(__990608)-simm1.0".
/// Returns (game, revision with its parentheses or "", SIMM, chip).
fn parse_chip(n: &str) -> Option<(&str, &str, u8, u8)> {
    let b = n.as_bytes();
    let mut i = 0;
    while i < b.len() && (b[i].is_ascii_lowercase() || b[i].is_ascii_digit()) {
        i += 1;
    }
    if i == 0 {
        return None;
    }
    let game = &n[..i];
    let mut j = i;
    let mut rev = "";
    if b.get(j) == Some(&b'(') {
        let close = j + n[j..].find(')')?;
        rev = &n[j..=close];
        j = close + 1;
    }
    let rest = &b[j..];
    if rest.len() == 8
        && &rest[..5] == b"-simm"
        && matches!(rest[5], b'1' | b'2')
        && rest[6] == b'.'
        && matches!(rest[7], b'0'..=b'3')
    {
        Some((game, rev, rest[5] - b'0', rest[7] - b'0'))
    } else {
        None
    }
}

/// The revisions a merged set holds of its program, as `read_set` names them ("(__990608)"; "" for chips with no
/// revision in their names), when a program SIMM is there in several (SIMM 1 first); empty when each SIMM is there
/// once, or the set cannot be read. For a window that lets the user pick one.
pub fn set_revisions(path: &str) -> Vec<String> {
    let Some(files) = SetFiles::open(path) else {
        return Vec::new();
    };
    let mut chips: std::collections::BTreeMap<(String, u8), BTreeSet<String>> = std::collections::BTreeMap::new();
    for n in files.names() {
        if let Some((g, r, simm, _)) = parse_chip(&n) {
            chips.entry((g.to_string(), simm)).or_default().insert(r.to_string());
        }
    }
    let games: BTreeSet<&String> = chips.keys().filter(|(_, s)| *s == 1).map(|(g, _)| g).collect();
    let [game] = games.into_iter().collect::<Vec<_>>()[..] else {
        return Vec::new();
    };
    for simm in [1u8, 2] {
        if let Some(revs) = chips.get(&(game.clone(), simm))
            && revs.len() > 1
        {
            return revs.iter().cloned().collect();
        }
    }
    Vec::new()
}

type Lanes = [Option<String>; 4];
/// The revisions of one SIMM of one game, in the order they were first met, each with its four chips.
type Revisions = Vec<(String, Lanes)>;

/// (chip name prefix, program image as stored: big-endian bytes from 06000000) from a MAME set.
pub fn read_set(path: &str, rev: Option<&str>, log: Log) -> Result<(String, Vec<u8>), String> {
    let mut files = SetFiles::open(path).ok_or_else(|| format!("{path}: not a folder and not a .zip"))?;
    // (game, SIMM) -> [(revision, the four chips)], revisions in the order they were first met; a merged set may
    // hold SIMM 2 under the plain name
    let mut chips: Vec<((String, u8), Revisions)> = Vec::new();
    for n in files.names() {
        if let Some((g, r, simm, lane)) = parse_chip(&n) {
            let key = (g.to_string(), simm);
            let k = match chips.iter().position(|(x, _)| *x == key) {
                Some(k) => k,
                None => {
                    chips.push((key, Vec::new()));
                    chips.len() - 1
                }
            };
            let revs = &mut chips[k].1;
            let q = match revs.iter().position(|(x, _)| x == r) {
                Some(q) => q,
                None => {
                    revs.push((r.to_string(), Default::default()));
                    revs.len() - 1
                }
            };
            revs[q].1[lane as usize] = Some(n.clone());
        }
    }
    let games: Vec<String> = chips
        .iter()
        .filter(|((_, simm), _)| *simm == 1)
        .map(|((g, _), _)| g.clone())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    if games.len() != 1 {
        return Err(format!(
            "{path}: expected the program chips of one game (<name>-simm1.0 .. simm1.3); found {}. A CD version keeps \
             its program on the CD image: use a NO CD set or a set that holds the SIMM contents.",
            if games.is_empty() { "none".to_string() } else { games.join(", ") }
        ));
    }
    let pre = games[0].clone();
    let mut image: Vec<u8> = Vec::new();
    let mut used: Vec<String> = Vec::new();
    for simm in [1u8, 2] {
        let empty = Vec::new();
        let revs = chips.iter().find(|((g, s), _)| *g == pre && *s == simm).map(|(_, r)| r).unwrap_or(&empty);
        if revs.is_empty() {
            if simm == 1 {
                return Err(format!("{path}: no SIMM 1 chips"));
            }
            break;
        }
        let mut sorted: Vec<&str> = revs.iter().map(|(r, _)| r.as_str()).collect();
        sorted.sort_unstable();
        if revs.len() > 1 && rev.is_none() {
            return Err(format!(
                "{path}: SIMM {simm} is there in several revisions ({}): say which with --rev (a part of the name is enough)",
                sorted.join(", ")
            ));
        }
        let mut pick: Vec<&str> =
            revs.iter().map(|(r, _)| r.as_str()).filter(|r| rev.is_none_or(|want| r.contains(want))).collect();
        if pick.is_empty() && revs.iter().any(|(r, _)| r.is_empty()) {
            pick = vec![""];
        }
        if pick.len() != 1 {
            return Err(format!(
                "{path}: --rev {} fits {} of the SIMM {simm} revisions ({})",
                rev.unwrap_or("None"),
                pick.len(),
                sorted.join(", ")
            ));
        }
        let lanes = &revs.iter().find(|(r, _)| r == pick[0]).ok_or_else(|| format!("{path}: no SIMM {simm} chips"))?.1;
        if lanes.iter().any(|l| l.is_none()) {
            return Err(format!("{path}: SIMM {simm} is incomplete (needs chips .0 to .3)"));
        }
        let names: Vec<String> = lanes.iter().flatten().cloned().collect();
        let mut data: Vec<Vec<u8>> = Vec::new();
        for n in &names {
            data.push(files.get(n)?);
        }
        if data.iter().any(|d| d.len() != data[0].len()) {
            return Err(format!("{path}: the chips of SIMM {simm} differ in size"));
        }
        // byte k of chip n is byte 4k + n of the program
        let len = data[0].len();
        let at = image.len();
        image.resize(at + 4 * len, 0);
        for (lane, d) in data.iter().enumerate() {
            for (k, &b) in d.iter().enumerate() {
                image[at + 4 * k + lane] = b;
            }
        }
        used.extend(names);
    }
    log(&format!("chips: {}", used.join(", ")));
    Ok((pre, image))
}

// ---------------------------------------------------------------------------------------------------------------
// the table of one image

/// [first halfword index, count, ...] of the true runs.
pub fn runs_of(sel: &[bool]) -> Vec<usize> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < sel.len() {
        if sel[i] {
            let start = i;
            while i < sel.len() && sel[i] {
                i += 1;
            }
            out.push(start);
            out.push(i - start);
        } else {
            i += 1;
        }
    }
    out
}

/// [(address, halfwords)] of the true runs.
fn spans(sel: &[bool]) -> Vec<(u32, usize)> {
    runs_of(sel).as_chunks::<2>().0.iter().map(|r| (BASE + 2 * r[0] as u32, r[1])).collect()
}

fn count(sel: &[bool]) -> usize {
    sel.iter().filter(|&&x| x).count()
}

/// --entry / --code / --data: addresses and inclusive ranges.
#[derive(Default, Clone)]
pub struct Hints {
    pub entries: Vec<u32>,
    pub code: Vec<(u32, u32)>,
    pub data: Vec<(u32, u32)>,
}

fn parse_hex(x: &str) -> Option<u64> {
    let t = x.trim();
    let t = t.strip_prefix("0x").or_else(|| t.strip_prefix("0X")).unwrap_or(t);
    if t.is_empty() || !t.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    u64::from_str_radix(t, 16).ok()
}

fn hint_addr(x: &str) -> Result<u32, String> {
    match parse_hex(x) {
        Some(v) if v & 1 == 0 && (BASE as u64..BASE as u64 + 0x0100_0000).contains(&v) => Ok(v as u32),
        _ => Err(format!("{x}: an even address from 06000000 to 06FFFFFE is expected")),
    }
}

fn hint_range(x: &str) -> Result<(u32, u32), String> {
    let (lo, hi) = match x.split_once('-') {
        Some((lo, hi)) if !hi.is_empty() => (lo, hi),
        Some((lo, _)) => (lo, lo),
        None => (x, x),
    };
    // the last BYTE of a range may be given: 0611C8C0-0611C8C7
    let hi = match parse_hex(hi) {
        Some(v) => format!("{:X}", v & !1),
        None => return Err(format!("{hi}: an even address from 06000000 to 06FFFFFE is expected")),
    };
    let (lo, hi) = (hint_addr(lo)?, hint_addr(&hi)?);
    if hi < lo {
        return Err(format!("{x}: the range runs backwards"));
    }
    Ok((lo, hi))
}

/// (entries, code ranges, data ranges) from --entry / --code / --data: addresses and inclusive ranges, hex.
pub fn parse_hints(entry: &[String], code: &[String], data: &[String]) -> Result<Hints, String> {
    Ok(Hints {
        entries: entry.iter().map(|x| hint_addr(x)).collect::<Result<_, _>>()?,
        code: code.iter().map(|x| hint_range(x)).collect::<Result<_, _>>()?,
        data: data.iter().map(|x| hint_range(x)).collect::<Result<_, _>>()?,
    })
}

/// What `analyze_image` found, one flag per halfword from 06000000 on.
pub struct Analyzed {
    /// The plain program (big-endian bytes).
    pub plain: Vec<u8>,
    pub inst: Vec<bool>,
    pub pad: Vec<bool>,
    pub data: Vec<bool>,
    /// Instructions reached from references (without the sweep and the hints).
    pub flow: Vec<bool>,
    /// The instructions that are a patch's (all false when no patch was put in).
    pub patch_inst: Vec<bool>,
    pub regions: Vec<(u32, u32)>,
    pub region_mask: Vec<bool>,
    /// In the code area and neither instruction, data the code reads nor padding.
    pub rest: Vec<bool>,
    /// A key-0 image whose padding is stored XORed like an instruction.
    pub pad_xored: bool,
    pub loose: Vec<u32>,
}

fn set_range(sel: &mut [bool], lo: u32, hi: u32, value: bool) {
    let a = ((lo - BASE) / 2) as usize;
    let b = ((hi - BASE) / 2 + 1) as usize;
    let b = b.min(sel.len());
    if a < b {
        sel[a..b].fill(value);
    }
}

/// A program image as dumped: the plain program and what each of its halfwords is.
/// patch: the runs of a patch to put into the program once it is analyzed (a plain program only; see
/// `widescreen::lay_patch`). The hints come after it and still win.
pub fn analyze_image(
    stored: &[u8],
    key: Key,
    log: Log,
    hints: &Hints,
    patch: Option<&[Run]>,
) -> Result<Analyzed, String> {
    if !stored.len().is_multiple_of(4) {
        return Err(format!("{} bytes: a program image is a whole number of 32-bit words", stored.len()));
    }
    if patch.is_some() && key != Key::Plain {
        return Err("a patch goes into a plain program".to_string());
    }
    let n = stored.len() / 2;
    let mut s16 = be16(stored);
    let (an, mut seen) = match key {
        Key::Plain => (sh2map::analyze(&bytes_of(&s16), BASE, log, None, &hints.entries)?, s16.clone()),
        Key::Zero => {
            let m = mask_table(BASE, stored.len(), 0, 0);
            let an = sh2map::analyze(&bytes_of(&s16), BASE, log, Some(&m), &hints.entries)?;
            // every halfword as the CPU would fetch it
            (an, s16.iter().zip(&m).map(|(a, b)| a ^ b).collect::<Vec<u16>>())
        }
        Key::Game(k1, k2) => {
            let m = mask_table(BASE, stored.len(), k1, k2);
            let seen: Vec<u16> = s16.iter().zip(&m).map(|(a, b)| a ^ b).collect();
            (sh2map::analyze(&bytes_of(&seen), BASE, log, None, &hints.entries)?, seen)
        }
    };
    let mut inst: Vec<bool> = an.flags.iter().map(|f| f & CODE != 0).collect();
    let flow: Vec<bool> = an.flags.iter().map(|f| f & FLOW != 0).collect();
    let mut data: Vec<bool> = an.flags.iter().map(|f| f & (LIT | TABLE) != 0).collect();
    let mut regions = an.regions;
    // the instructions that are a patch's
    let mut patch_inst = vec![false; n];
    if let Some(runs) = patch {
        let (patched, merged) = lay_patch(&bytes_of(&s16), &mut inst, &mut data, &regions, runs);
        regions = merged;
        s16 = be16(&patched);
        seen = s16.clone();
        for r in runs {
            let (lo, hi) = ((r.off / 2).min(n), ((r.off + r.new.len()) / 2).min(n));
            patch_inst[lo..hi].copy_from_slice(&inst[lo..hi]);
        }
        let size = runs.iter().map(|r| r.new.len()).sum::<usize>() / 2;
        let code = runs.iter().flat_map(|r| r.code.iter()).map(|&(_, k)| k).sum::<usize>() / 2;
        log(&format!(
            "widescreen patch put in after the analysis: of its {size} halfwords {code} are instructions and {} data, as \
             the patch file lists them",
            size as i64 - code as i64
        ));
    }
    for &(lo, hi) in &hints.code {
        set_range(&mut inst, lo, hi, true); // what the user says outright wins over the analysis
    }
    for &(lo, hi) in &hints.data {
        set_range(&mut inst, lo, hi, false);
    }
    if !hints.entries.is_empty() || !hints.code.is_empty() || !hints.data.is_empty() {
        log(&format!(
            "hints: {} entry address(es) followed, {} range(s) taken as instructions, {} as data",
            hints.entries.len(),
            hints.code.len(),
            hints.data.len()
        ));
    }
    let mut region = vec![false; n];
    for &(lo, hi) in &regions {
        let a = (((lo - BASE) / 2) as usize).min(n);
        let b = (((hi - BASE) / 2) as usize).min(n);
        if a < b {
            region[a..b].fill(true);
        }
    }
    let rest: Vec<bool> = (0..n).map(|i| region[i] && !inst[i] && !data[i]).collect();
    let mut pad: Vec<bool> = (0..n).map(|i| rest[i] && is_pad(seen[i])).collect();
    let mut pad_xored = false;
    let plain: Vec<u16> = if key == Key::Zero {
        // Capcom's own key-0 image (2nd Impact) has the padding between routines XORed like an instruction;
        // Darksoft's Custom files and the ones this tool writes leave it plain. One or two halfwords that decode
        // to a padding value by chance do not make an image of the first kind.
        pad_xored = !an.plain_pad;
        if !pad_xored {
            pad = vec![false; n];
        }
        // the cart decodes what it executes
        (0..n).map(|i| if inst[i] || pad[i] { seen[i] } else { s16[i] }).collect()
    } else {
        seen
    };
    let rest: Vec<bool> = (0..n).map(|i| rest[i] && !pad[i]).collect();
    Ok(Analyzed {
        plain: bytes_of(&plain),
        inst,
        pad,
        data,
        flow,
        patch_inst,
        regions,
        region_mask: region,
        rest,
        pad_xored,
        loose: an.loose,
    })
}

/// A string as Python's json module writes it (ASCII only).
fn json_string(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            ' '..='~' => out.push(c),
            _ => {
                let mut buf = [0u16; 2];
                for u in c.encode_utf16(&mut buf) {
                    out.push_str(&format!("\\u{u:04x}"));
                }
            }
        }
    }
    out.push('"');
    out
}

fn json_numbers(v: &[usize]) -> String {
    let mut out = String::with_capacity(v.len() * 7 + 2);
    out.push('[');
    for (k, x) in v.iter().enumerate() {
        if k != 0 {
            out.push(',');
        }
        out.push_str(&x.to_string());
    }
    out.push(']');
    out
}

fn words_line(addr: u32, cnt: usize, words: &[u16]) -> String {
    let i = ((addr - BASE) / 2) as usize;
    let shown: Vec<String> = (i..(i + cnt).min(i + 10)).map(|k| format!("{:04X}", words[k])).collect();
    format!("  {addr:08X} +{cnt:<4} {}", shown.join(" "))
}

fn suffixed(stem: &Path, suffix: &str) -> PathBuf {
    let mut s = stem.as_os_str().to_os_string();
    s.push(suffix);
    PathBuf::from(s)
}

/// The Custom SH2 form of a plain program: the selected halfwords XORed with the key-0 mask.
fn custom_image(a: &Analyzed) -> Vec<u8> {
    let p16 = be16(&a.plain);
    let m0 = mask_table(BASE, a.plain.len(), 0, 0);
    // an official key-0 image has its padding XORed too
    let out: Vec<u16> =
        (0..p16.len()).map(|i| if a.inst[i] || (a.pad_xored && a.pad[i]) { p16[i] ^ m0[i] } else { p16[i] }).collect();
    bytes_of(&out)
}

/// Print what the analysis found and write the table files and the images asked for ("standard", "custom").
#[allow(clippy::too_many_arguments)]
pub fn finish(
    name: &str,
    title: &str,
    chips: Option<&str>,
    a: &Analyzed,
    out: &str,
    images: &[&str],
    dump: Option<&[u8]>,
    patch: Option<&str>,
    log: Log,
) -> Result<(), String> {
    let regions: Vec<String> = a.regions.iter().map(|&(lo, hi)| format!("{lo:08X}-{hi:08X}")).collect();
    log(&format!("code area: {}", regions.join(", ")));
    let n_inst = count(&a.inst);
    let n_pad = count(&a.pad);
    let mine = &a.patch_inst;
    let n_mine = count(mine);
    // stock code the patch replaced is no instruction any more
    let flow: Vec<bool> = if n_mine != 0 {
        (0..a.inst.len()).map(|i| a.flow[i] && a.inst[i] && !mine[i]).collect()
    } else {
        a.flow.clone()
    };
    log(&format!(
        "instructions: {} halfwords ({} reached from references, {} more in stretches nothing refers to{})",
        n_inst,
        count(&flow),
        (0..a.inst.len()).filter(|&i| a.inst[i] && !flow[i] && !mine[i]).count(),
        if n_mine != 0 { format!(", {n_mine} of the widescreen patch") } else { String::new() }
    ));
    log(&format!(
        "in the code area besides: {} halfwords of data the code reads (literals, switch tables), {} of padding (FFFF, \
         0000, nop), {} others",
        (0..a.data.len()).filter(|&i| a.data[i] && a.region_mask[i]).count(),
        n_pad,
        count(&a.rest)
    ));
    let p16 = be16(&a.plain);
    let left = spans(&a.rest);
    if !left.is_empty() {
        log(&format!(
            "the others, {} stretches (tables reached through a register, as a rule; look at them):",
            left.len()
        ));
        for &(addr, cnt) in left.iter().take(40) {
            log(&words_line(addr, cnt, &p16));
        }
        if left.len() > 40 {
            log(&format!("  ... and {} more", left.len() - 40));
        }
    }
    std::fs::create_dir_all(out).map_err(|e| format!("{out}: {e}"))?;
    let stem = Path::new(out).join(name);
    let shown = stem.display().to_string();
    let hash = sha256_hex(&a.plain);
    let mut doc = String::new();
    doc.push_str("{\"format\":\"cps3-instruction-table-1\",\"game\":");
    doc.push_str(&json_string(title));
    doc.push_str(",\"chips\":");
    doc.push_str(&chips.map(json_string).unwrap_or_else(|| "null".to_string()));
    doc.push_str(&format!(
        ",\"base\":\"{BASE:08X}\",\"bytes\":{},\"plain_sha256\":\"{hash}\",\"code_regions\":[",
        a.plain.len()
    ));
    let pairs: Vec<String> = a.regions.iter().map(|&(lo, hi)| format!("[\"{lo:08X}\",\"{hi:08X}\"]")).collect();
    doc.push_str(&pairs.join(","));
    doc.push_str(&format!(
        "],\"instructions\":{n_inst},\"padding\":{n_pad},\"padding_stored\":\"{}\",\"instruction_runs\":",
        if a.pad_xored { "xored" } else { "plain" }
    ));
    doc.push_str(&json_numbers(&runs_of(&a.inst)));
    doc.push_str(",\"padding_runs\":");
    doc.push_str(&json_numbers(&runs_of(&a.pad)));
    doc.push_str(",\"data_runs\":");
    doc.push_str(&json_numbers(&runs_of(&a.data)));
    if let Some(name) = patch {
        doc.push_str(",\"widescreen_patch\":");
        doc.push_str(&json_string(name));
    }
    doc.push_str("}\n");
    write_file(&suffixed(&stem, "-table.json"), doc.as_bytes())?;
    // the bitmap: one bit per halfword, most significant bit first
    let mut bits = vec![0u8; a.inst.len().div_ceil(8)];
    for (i, &x) in a.inst.iter().enumerate() {
        if x {
            bits[i / 8] |= 0x80 >> (i % 8);
        }
    }
    write_file(&suffixed(&stem, "-table.bin"), &bits)?;
    log(&format!("written: {shown}-table.json, {shown}-table.bin"));
    if !images.is_empty() {
        let custom = custom_image(a);
        for kind in ["standard", "custom"] {
            if images.contains(&kind) {
                let img: &[u8] = if kind == "standard" { &a.plain } else { &custom };
                write_file(&suffixed(&stem, &format!("-{kind}.bin")), img)?;
            }
        }
        let names: Vec<String> = images.iter().map(|kind| format!("{shown}-{kind}.bin")).collect();
        log(&format!("written: {} (program data: keep an image of a game to yourself)", names.join(", ")));
        if let Some(dump) = dump {
            log(&format!("  the Custom image is the input itself: {}", if custom == dump { "yes" } else { "NO" }));
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------------------------------------------
// the commands

#[derive(Default, Clone)]
pub struct TableArgs {
    /// A MAME set that holds the SIMM contents, as a .zip or a folder.
    pub set: String,
    /// One of `GAMES`; None: taken from the chip names.
    pub game: Option<String>,
    /// Which revision, when the set holds several (a part of the name is enough).
    pub rev: Option<String>,
    pub out: String,
    /// Also write the Standard and Custom program images.
    pub images: bool,
    /// Make Darksoft's changes for his BIOS first (region from his menu, cart ID, Red Earth's CD check).
    pub ultrabios: bool,
    /// Apply this project's widescreen patch first, when one fits the program.
    pub widescreen: bool,
    /// Put in Darksoft's fix of the Ken vs Makoto reset (3rd Strike 990512 only).
    pub makoto_fix: bool,
    /// A folder with the patch files; None: the ones built in.
    pub patches: Option<String>,
    pub entry: Vec<String>,
    pub code: Vec<String>,
    pub data: Vec<String>,
}

/// Make the instruction table of an official NO CD set.
pub fn cmd_table(a: &TableArgs, log: Log) -> Result<(), String> {
    let (pre, stored) = read_set(&a.set, a.rev.as_deref(), log)?;
    let name = a.game.clone().unwrap_or_else(|| pre.clone());
    let Some(g) = game(&name) else {
        let all: Vec<&str> = GAMES.iter().map(|g| g.name).collect();
        return Err(format!(
            "chips named \"{pre}\": not a game this knows; say which with --game ({})",
            all.join(", ")
        ));
    };
    log(&format!(
        "{}: {} program SIMM(s), {}",
        g.title,
        stored.len() / 0x80_0000,
        match g.key {
            None => "stored for key 0 (instructions XORed, data plain)".to_string(),
            Some((k1, k2)) => format!("stored XORed whole with the key {k1:08X} {k2:08X}"),
        }
    ));
    let key = match g.key {
        None => Key::Zero,
        Some((k1, k2)) => Key::Game(k1, k2),
    };
    let dump = if key == Key::Zero { Some(stored.clone()) } else { None };
    let ultrabios = if a.ultrabios { Some(true) } else { None };
    let (stored, patch) = identify(Some(&name), stored, key, ultrabios, a.patches.as_deref(), true, a.makoto_fix, log)?;
    let (stored, key, marks) = widescreen(stored, key, patch, a.widescreen, log)?;
    let hints = parse_hints(&a.entry, &a.code, &a.data)?;
    let an = analyze_image(
        &stored,
        key,
        &mut |line: &str| log(&format!("  {line}")),
        &hints,
        marks.as_ref().map(|p| p.runs.as_slice()),
    )?;
    let images: &[&str] = if a.images { &["standard", "custom"] } else { &[] };
    let dump = if key == Key::Zero { dump.as_deref() } else { None };
    finish(&name, g.title, Some(&pre), &an, &a.out, images, dump, marks.as_ref().map(|p| p.name), log)
}

#[derive(Default, Clone)]
pub struct ConvertArgs {
    /// A raw program image: the bytes from 06000000 on as the CPU sees them, 8 or 16 MB.
    pub image: String,
    /// true: the image is plain and is written in Custom form; false: the other way.
    pub to_custom: bool,
    pub out: String,
    /// Name for the files written; None: the image's file name.
    pub name: Option<String>,
    pub entry: Vec<String>,
    pub code: Vec<String>,
    pub data: Vec<String>,
}

fn image_size_error(path: &str, len: usize) -> String {
    format!("{path}: {len} bytes; a program image is 8 MB (one SIMM) or 16 MB (two)")
}

/// A raw program image (bytes from 06000000 on, as the CPU sees them) from one form to the other.
pub fn cmd_convert(a: &ConvertArgs, log: Log) -> Result<(), String> {
    let img = read_file(&a.image)?;
    if img.len() != 0x80_0000 && img.len() != 0x100_0000 {
        return Err(image_size_error(&a.image, img.len()));
    }
    let name = match &a.name {
        Some(n) if !n.is_empty() => n.clone(),
        _ => Path::new(&a.image).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default(),
    };
    if a.to_custom {
        log(&format!("{}: taken as a plain (Standard SH2) program; finding its instructions", a.image));
        let hints = parse_hints(&a.entry, &a.code, &a.data)?;
        let an = analyze_image(&img, Key::Plain, &mut |line: &str| log(&format!("  {line}")), &hints, None)?;
        finish(&name, &name, None, &an, &a.out, &["custom"], None, None, log)
    } else {
        log(&format!("{}: taken as a key-0 (Custom SH2) image; following it the way the cart does", a.image));
        let hints = parse_hints(&a.entry, &a.code, &a.data)?;
        let an = analyze_image(&img, Key::Zero, &mut |line: &str| log(&format!("  {line}")), &hints, None)?;
        if !an.loose.is_empty() {
            let mut loose = an.loose.clone();
            loose.sort_unstable();
            let first: Vec<String> = loose.iter().take(8).map(|x| format!("{x:08X}")).collect();
            log(&format!(
                "  {} stretches nothing refers to start behind data the image does not explain; if a table sits right \
                 in front of one of them, its last halfwords may have been taken for instructions (--data keeps a \
                 range as data). First ones: {}",
                loose.len(),
                first.join(", ")
            ));
        }
        if an.pad_xored {
            log(&format!(
                "  the padding between routines is stored XORed too ({} halfwords), as in Capcom's own 2nd Impact image",
                count(&an.pad)
            ));
        }
        finish(&name, &name, None, &an, &a.out, &["standard"], None, None, log)
    }
}

#[derive(Clone)]
pub struct CheckArgs {
    /// A Standard and a Custom image (two raw files); empty with `pack`.
    pub images: Vec<String>,
    /// A Darksoft pack folder (the one that holds "SIMM 1-2"), with `bank`.
    pub pack: Option<String>,
    pub bank: Option<i64>,
    /// How many stretches of each kind to list.
    pub list: i64,
}

impl Default for CheckArgs {
    fn default() -> Self {
        CheckArgs { images: Vec::new(), pack: None, bank: None, list: 20 }
    }
}

/// Compare a Custom image with its Standard one.
pub fn cmd_check(a: &CheckArgs, log: Log) -> Result<(), String> {
    let (std_img, cus_img) = if let Some(pack) = &a.pack {
        let bank = match a.bank {
            Some(b) if (0..darksoft::NBANK as i64).contains(&b) => b as usize,
            _ => return Err("check --pack: say which bank with --bank (0 to 7)".to_string()),
        };
        let root = Path::new(pack).join("SIMM 1-2");
        (darksoft::read_program_bank(&root, bank, "Standard")?, darksoft::read_program_bank(&root, bank, "Custom")?)
    } else if a.images.len() == 2 {
        const SIMM: u64 = 0x80_0000;
        for p in &a.images {
            let size = std::fs::metadata(p).map_err(|e| format!("{p}: {e}"))?.len();
            if size != SIMM && size != 2 * SIMM {
                return Err(format!(
                    "{p}: {size} bytes; a program image is 8 MB (one SIMM) or 16 MB (two){}",
                    if size == 4 * SIMM {
                        ". This looks like a file of a Darksoft pack, which holds half of every word of eight games: \
                         give the pack folder and a bank instead (--pack DIR --bank N)"
                    } else {
                        ""
                    }
                ));
            }
        }
        (read_file(&a.images[0])?, read_file(&a.images[1])?)
    } else {
        return Err("check: give a Standard and a Custom image, or --pack and --bank".to_string());
    };
    if std_img.len() != cus_img.len() {
        return Err("the two images differ in size".to_string());
    }
    if !std_img.len().is_multiple_of(4) {
        return Err(format!("{} bytes: a program image is a whole number of 32-bit words", std_img.len()));
    }
    let (s16, c16) = (be16(&std_img), be16(&cus_img));
    let n = s16.len();
    let m = mask_table(BASE, std_img.len(), 0, 0);
    // where the mask is 0 the two forms are the same bytes
    let live: Vec<bool> = m.iter().map(|&x| x != 0).collect();
    let enc: Vec<bool> = (0..n).map(|i| c16[i] == (s16[i] ^ m[i]) && live[i]).collect();
    let other: Vec<bool> = (0..n).map(|i| c16[i] != s16[i] && !enc[i]).collect();
    if !enc.iter().any(|&x| x) {
        return Err(
            "the Custom image has no halfword stored XORed with the key-0 mask: it is not in Custom form".to_string()
        );
    }
    let n_other = count(&other);
    if n_other > 64 {
        return Err(format!(
            "{n_other} halfwords of the Custom image are neither the Standard value nor its XORed form: the two are not \
             the same program (another revision?)"
        ));
    }
    let an = sh2map::analyze(&std_img, BASE, &mut |_: &str| {}, None, &[])?;
    let flow: Vec<bool> = an.flags.iter().map(|f| f & FLOW != 0).collect();
    let code: Vec<bool> = an.flags.iter().map(|f| f & CODE != 0).collect();
    let data: Vec<bool> = an.flags.iter().map(|f| f & (LIT | TABLE) != 0).collect();
    log(&format!(
        "Custom image: {} halfwords stored as instructions; the analysis of the Standard program finds {} ({} reached \
         from references)",
        count(&enc),
        (0..n).filter(|&i| code[i] && live[i]).count(),
        (0..n).filter(|&i| flow[i] && live[i]).count()
    ));
    log(&format!("both: {}", (0..n).filter(|&i| enc[i] && code[i]).count()));
    let kinds: [(&str, Vec<bool>); 4] = [
        (
            "reached from references, stored PLAIN in the Custom image (a security cart executes garbage if it gets there)",
            (0..n).map(|i| flow[i] && !enc[i] && live[i]).collect(),
        ),
        (
            "in stretches nothing refers to, stored plain (never run unless something reaches them through a computed address)",
            (0..n).map(|i| code[i] && !flow[i] && !enc[i] && live[i]).collect(),
        ),
        (
            "stored encrypted, read by the code as DATA (the read returns garbage)",
            (0..n).map(|i| enc[i] && data[i]).collect(),
        ),
        (
            "stored encrypted, not an instruction to the analysis",
            (0..n).map(|i| enc[i] && !code[i] && !data[i]).collect(),
        ),
    ];
    for (title, sel) in &kinds {
        let sp = spans(sel);
        log(&format!("{title}: {} halfwords in {} stretches", count(sel), sp.len()));
        // the first --list of them (a negative number counts from the end, as a Python slice does)
        let shown =
            if a.list >= 0 { (a.list as usize).min(sp.len()) } else { (sp.len() as i64 + a.list).max(0) as usize };
        for &(addr, cnt) in &sp[..shown] {
            log(&words_line(addr, cnt, &s16));
        }
        if sp.len() as i64 > a.list {
            log(&format!("  ... and {} more (--list N shows more)", sp.len() as i64 - a.list));
        }
    }
    if n_other != 0 {
        let first: Vec<String> = spans(&other).iter().take(8).map(|&(x, _)| format!("{x:08X}")).collect();
        log(&format!("{n_other} halfwords differ in some other way (checksum bytes, as a rule): {}", first.join(", ")));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chip_names() {
        assert_eq!(parse_chip("sfiii3-simm1.0"), Some(("sfiii3", "", 1, 0)));
        assert_eq!(parse_chip("sfiii3(__990608)-simm1.3"), Some(("sfiii3", "(__990608)", 1, 3)));
        assert_eq!(parse_chip("jojoba-simm2.2"), Some(("jojoba", "", 2, 2)));
        assert_eq!(parse_chip("sfiii3-simm3.0"), None); // graphics
        assert_eq!(parse_chip("sfiii3-simm1.4"), None);
        assert_eq!(parse_chip("SFIII3-simm1.0"), None);
        assert_eq!(parse_chip("sfiii3-simm1.0.bak"), None);
        assert_eq!(parse_chip("sfiii3(x-simm1.0"), None);
        assert_eq!(parse_chip("-simm1.0"), None);
    }

    #[test]
    fn hints() {
        let v = |x: &[&str]| x.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let h =
            parse_hints(&v(&["0600F1B2"]), &v(&["0611C8C0-0611C8C7"]), &v(&["06001660-06001660", "06001670"])).unwrap();
        assert_eq!(h.entries, vec![0x0600F1B2]);
        assert_eq!(h.code, vec![(0x0611C8C0, 0x0611C8C6)]); // the last BYTE of a range may be given
        assert_eq!(h.data, vec![(0x06001660, 0x06001660), (0x06001670, 0x06001670)]);
        assert!(parse_hints(&v(&["0600F1B3"]), &[], &[]).is_err()); // odd
        assert!(parse_hints(&v(&["05FFFFFE"]), &[], &[]).is_err()); // below the program
        assert!(parse_hints(&v(&["07000000"]), &[], &[]).is_err()); // behind it
        assert!(parse_hints(&[], &v(&["06001000-06000FFE"]), &[]).is_err()); // backwards
        assert!(parse_hints(&[], &[], &v(&["here"])).is_err());
    }

    #[test]
    fn runs() {
        assert_eq!(runs_of(&[false, true, true, false, true]), vec![1, 2, 4, 1]);
        assert_eq!(runs_of(&[true, true]), vec![0, 2]);
        assert!(runs_of(&[false; 5]).is_empty());
        assert!(runs_of(&[]).is_empty());
    }

    #[test]
    fn json_strings_as_python_writes_them() {
        assert_eq!(json_string("JoJo's Venture"), "\"JoJo's Venture\"");
        assert_eq!(json_string("a\"b\\c\n"), "\"a\\\"b\\\\c\\n\"");
        assert_eq!(json_string("caf\u{e9} \u{1F600}"), "\"caf\\u00e9 \\ud83d\\ude00\"");
        assert_eq!(json_string("\u{1}\u{7f}"), "\"\\u0001\\u007f\"");
    }

    #[test]
    fn games() {
        assert!(game("sfiii2").unwrap().key.is_none());
        assert_eq!(game("warzard").unwrap().key, game("redearth").unwrap().key);
        assert!(game("sfiii4").is_none());
    }
}
