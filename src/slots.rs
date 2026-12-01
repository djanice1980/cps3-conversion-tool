//! A pack built slot by slot, and the files of a cps3-nos kit: the commands `pack-list`, `slots` and `to-nos`
//! (port of that block of tools/cps3table.py).
//!
//! `slots` makes a NEW pack folder and never writes into the pack it starts from. Each slot is then filled by the
//! code of `copy-bank` (a bank of the pack) or of `to-darksoft` (a set or plain image of yours).

use crate::kit::{Makoto, SUM_BYTE, darksoft_changes, makoto_state};
use crate::pack::{
    CopyBankArgs, NBANK, ToDarksoftArgs, bin_files, cmd_copy_bank, cmd_to_darksoft, is_zip, pack_gfx_read,
    pack_gfx_write, pack_program_read, real_path, suffix,
};
use crate::table::{GAMES, Key, Log, game, read_set, sha256_hex};
use crate::widescreen::{Patch, SIMM, State, as_plain, load_patches, official_name, patch_state, with_changes};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

/// What each of Darksoft's own Standard SH2 banks is: SHA-256 of the SIMM 1 program with the sum byte 067FEE07
/// set to 00 (as in the table of his SIMM 1 bytes) -> the game.
const BANK_NAMES: [(&str, &str); 9] = [
    ("e42487ce75185204db20c5630ffbcbcbf4c05158198acb4993a90bf386059774", "Street Fighter III New Generation 970204"),
    ("be0f6733c026086842fa253fa8730a23bc4688ecbe48fb206015f195b05d19b3", "Red Earth / Warzard 961121"),
    (
        "7c85c4735a81be23f3c665f28dd06d8dca835ec45e1547378f415fb1c05ffc4c",
        "Red Earth / Warzard 961121 (with his Warzard fix of 2021-04-02)",
    ),
    ("386ef7eea7a120cca1c0bf0900f0dcc85d5d6a2ccb67d96132d2fa2b0ae2d036", "Street Fighter III 2nd Impact 970930"),
    ("cd643fd75daaf75380f8d68eee4038bd4e546cfbac6ff9cc2090597566a1b55c", "JoJo's Venture 981202"),
    ("6a8c87b03116e17aba7b9bdee71a21806a743a8b6ca107c506f2fcf8fd9f8504", "JoJo's Bizarre Adventure (HFTF) 990913"),
    ("07bfbe444aaf3779559f8902919fe6828cca5eb7eb729eb8da24bad68762ca89", "Street Fighter III 3rd Strike 990512"),
    (
        "8e48fc68b93bf6141e8ea3e591b0067bfb9c3a4eaf3da9e35e406c76a9218fa6",
        "Street Fighter III 3rd Strike 990608 (his \"Makoto Fix\" bank: Capcom's fixed revision)",
    ),
    ("5e46d09d87c54a735eda93aa53da7cdf450261b9ed9bd2d886c52e530136dda5", "Street Fighter III 4rd Strike"),
];

/// Darksoft's Standard SH2 file of 2nd Impact (in BANK_NAMES above). 2nd Impact is officially a key-0 program, so
/// his Custom file is the official program and his Standard file is that program decoded with his table: where the
/// table lacks an instruction (348 halfwords), the Standard file still holds it encrypted. `slots` makes the
/// Standard program anew from the bank's Custom program.
const DARKSOFT_2I: &str = "386ef7eea7a120cca1c0bf0900f0dcc85d5d6a2ccb67d96132d2fa2b0ae2d036";
/// That program with every instruction decoded (the same SHA-256 rule): what `slots` writes, and what the official
/// set gives with Darksoft's changes.
const CORRECTED: [(&str, &str); 1] = [(
    "86c1e4b98b4d9d0fb81c91802d493d6c78df9adade0a8f090c9ce3e7dc95c762",
    "Street Fighter III 2nd Impact 970930, the Standard SH2 file corrected",
)];
const STD_FIX_NOTE: &str = "; its Standard SH2 program corrected (Darksoft's file leaves instructions encrypted)";

fn simm1_hash(std_img: &[u8]) -> String {
    let mut simm1 = std_img[..SIMM.min(std_img.len())].to_vec();
    if let Some(b) = simm1.get_mut(SUM_BYTE) {
        *b = 0;
    }
    sha256_hex(&simm1)
}

/// Is this Standard SH2 program Darksoft's own file of 2nd Impact?
pub fn standard_fix_fits(std_img: &[u8]) -> bool {
    simm1_hash(std_img) == DARKSOFT_2I
}

/// The game a program is, by its title text, for a program that no checksum and no patch names. Looked for in the
/// plain program in this order, the first found is the one: 3rd Strike still holds 2nd Impact's title, and HFTF
/// holds "VENTURE".
const BANK_MARKS: [(&[u8], &str); 5] = [
    (b"3rd STRIKE", "Street Fighter III 3rd Strike"),
    (b"STREET FIGHTER $ 2ND IMPACT", "Street Fighter III 2nd Impact"),
    (b"HERITAGE", "JoJo's Bizarre Adventure (HFTF)"),
    (b"VENTURE", "JoJo's Venture"),
    (b"NEW GENERATION", "Street Fighter III New Generation"),
];

/// Bytes of one bank in a graphics file.
const GFX_BANK: usize = 0x100_0000;

fn holds(haystack: &[u8], needle: &[u8]) -> bool {
    !needle.is_empty() && haystack.windows(needle.len()).any(|w| w == needle)
}

/// What the Standard SH2 program of a bank is, as far as this tool can tell: (text, a widescreen patch fits).
pub fn bank_name(std_img: &[u8], patches: &[Patch]) -> (String, bool) {
    let simm1 = &std_img[..SIMM.min(std_img.len())];
    if (simm1.len() == SIMM && simm1.iter().all(|&b| b == 0xFF)) || simm1.iter().all(|&b| b == 0) {
        return ("empty".to_string(), false);
    }
    let (text, fits) = bank_name_of(std_img, patches);
    if makoto_state(std_img) == Makoto::Applied {
        const WIDE: &str = ", with the widescreen patch";
        let and_wide = if text.contains(WIDE) { " and the widescreen patch" } else { "" };
        return (format!("{}, with Darksoft's Makoto fix{and_wide}", text.replace(WIDE, "")), fits);
    }
    (text, fits)
}

fn bank_name_of(std_img: &[u8], patches: &[Patch]) -> (String, bool) {
    let hash = simm1_hash(std_img);
    if let Some((_, name)) = CORRECTED.iter().find(|(h, _)| *h == hash) {
        return (name.to_string(), false);
    }
    let known = BANK_NAMES.iter().find(|(h, _)| *h == hash).map(|(_, name)| *name);
    let mut fits: Option<&str> = None;
    for p in patches {
        match patch_state(std_img, &p.runs).0 {
            State::Applied => return (format!("{}, with the widescreen patch", p.label), false),
            State::Fits if fits.is_none() => fits = Some(p.label),
            _ => {}
        }
    }
    if let Some(known) = known {
        return (format!("{known}, Darksoft's own file"), fits.is_some());
    }
    if let Some(label) = fits {
        return (label.to_string(), true);
    }
    for (mark, name) in BANK_MARKS {
        if holds(std_img, mark) {
            return (format!("{name} (by its title text; not a version this tool knows by checksum)"), false);
        }
    }
    ("a program this tool has no name for".to_string(), false)
}

/// The patches: the ones built in, or the ones of a folder; none when that folder is not there.
fn patches_or_none(folder: Option<&str>) -> Result<Vec<Patch>, String> {
    match folder.filter(|f| !f.is_empty()) {
        None => load_patches(None),
        Some(dir) if Path::new(dir).is_dir() => load_patches(Some(dir)),
        Some(_) => Ok(Vec::new()),
    }
}

#[derive(Default, Clone, PartialEq, Eq, Debug)]
pub struct PackListArgs {
    /// The folder that holds "SIMM 1-2" and "SIMM 3-6".
    pub pack: String,
    /// A folder with the patch files; None: the ones built in.
    pub patches: Option<String>,
}

/// What each bank of a Darksoft pack holds. Returns, per bank, (the text, a widescreen patch fits, the Makoto fix).
pub fn cmd_pack_list(a: &PackListArgs, log: Log) -> Result<Vec<(String, bool, Makoto)>, String> {
    let patches = patches_or_none(a.patches.as_deref())?;
    let mut out = Vec::new();
    for bank in 0..NBANK {
        let std_img = pack_program_read(&a.pack, bank, "Standard")?;
        let (text, fits) = bank_name(&std_img, &patches);
        log(&format!("bank {bank}: {text}{}", if fits { "; a widescreen patch fits" } else { "" }));
        out.push((text, fits, makoto_state(&std_img)));
    }
    Ok(out)
}

/// The files of a pack: (folder in the pack, start of the file name, bytes).
fn pack_files() -> Vec<(String, String, u64)> {
    let mut out = Vec::new();
    for kind in ["Standard", "Custom"] {
        for simm in 1..=2 {
            for u in ["U9", "U10"] {
                out.push((
                    format!("SIMM 1-2/{kind} SH2"),
                    format!("SIMM{simm}_Jumper_{u}_{kind}SH2"),
                    (NBANK * SIMM / 2) as u64,
                ));
            }
        }
    }
    for n in 3..=6 {
        out.push(("SIMM 3-6".to_string(), format!("SIMM{n}_Final"), (NBANK * GFX_BANK) as u64));
    }
    out
}

fn io_error(path: &Path, e: std::io::Error) -> String {
    format!("{}: {e}", path.display())
}

/// Make the pack folder `out`: a copy of the pack `source`, or with source None eight empty banks (FF).
fn new_pack(source: Option<&str>, out: &str) -> Result<(), String> {
    for (sub, stem, size) in pack_files() {
        let to = Path::new(out).join(&sub);
        std::fs::create_dir_all(&to).map_err(|e| io_error(&to, e))?;
        let Some(source) = source else {
            let path = to.join(format!("{stem}.bin"));
            let mut f = std::fs::File::create(&path).map_err(|e| io_error(&path, e))?;
            let block = vec![0xFFu8; 0x10_0000];
            for _ in 0..size / 0x10_0000 {
                f.write_all(&block).map_err(|e| io_error(&path, e))?;
            }
            continue;
        };
        let d = Path::new(source).join(&sub);
        let names = bin_files(&d, &stem);
        if names.is_empty() {
            return Err(format!("{}: no file {stem}*.bin; not a whole Darksoft pack", d.display()));
        }
        for name in names {
            // the contents only: the new file is an ordinary file of the user's, whatever the source's rights are
            let (from, path) = (d.join(&name), to.join(&name));
            let mut src = std::fs::File::open(&from).map_err(|e| io_error(&from, e))?;
            let mut dst = std::fs::File::create(&path).map_err(|e| io_error(&path, e))?;
            std::io::copy(&mut src, &mut dst).map_err(|e| io_error(&path, e))?;
        }
    }
    Ok(())
}

/// The suffixes of the graphics SIMM that the pack has several files of (2021-04-02: _MakotoFIX and _reTHIRD of
/// SIMM 5), or [None] when every graphics SIMM is one file.
fn gfx_variants(pack: &str) -> Vec<Option<String>> {
    let d = Path::new(pack).join("SIMM 3-6");
    for n in 3..=6 {
        let stem = format!("SIMM{n}_Final");
        let fs = bin_files(&d, &stem);
        if fs.len() > 1 {
            return fs.iter().map(|f| Some(suffix(f, &stem).to_string())).collect();
        }
    }
    vec![None]
}

fn digits(text: &str) -> Option<usize> {
    if !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit()) { text.parse().ok() } else { None }
}

/// "all" or "0,3,5" -> the set of slot numbers.
fn slot_numbers(text: Option<&str>, what: &str) -> Result<BTreeSet<usize>, String> {
    let Some(text) = text else {
        return Ok(BTreeSet::new());
    };
    if text == "all" {
        return Ok((0..NBANK).collect());
    }
    let mut out = BTreeSet::new();
    for part in text.split(',') {
        match digits(part) {
            Some(n) if n < NBANK => {
                out.insert(n);
            }
            _ => {
                return Err(format!(
                    "{what}: slot numbers 0 to 7 with commas between them, or \"all\" (got \"{text}\")"
                ));
            }
        }
    }
    Ok(out)
}

/// What goes into a slot.
enum Source {
    /// A bank of the pack given with `pack`.
    Bank(usize),
    /// A set or plain image.
    File(String),
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct SlotsArgs {
    /// The pack folder to make: a new or empty folder.
    pub out: String,
    /// The pack to start from (only read); None: eight empty banks.
    pub pack: Option<String>,
    /// What goes into a slot, as "N=SOURCE": N from 0 to 7, SOURCE "bank:K" for bank K of `pack`, or a set or
    /// plain image.
    pub slot: Vec<String>,
    /// The slots to put the widescreen patch into: "N,N" or "all". A slot named here and not in `slot` is the
    /// pack's own bank; a slot named must hold a program a patch fits; "all" takes the slots where one does.
    pub widescreen: Option<String>,
    /// The slots to put Darksoft's Makoto fix into: "N,N" or "all", as `widescreen` (3rd Strike 990512 only).
    pub makoto_fix: Option<String>,
    /// The game of a slot given a plain image (or a set with chips this tool does not name), as "N=NAME".
    pub game: Vec<String>,
    /// For a set of a slot that holds several revisions: which one, as "N=TEXT" (a part of its chip names).
    pub rev: Vec<String>,
    /// Correct Darksoft's Standard SH2 file of 2nd Impact wherever the new pack holds it. On by default.
    pub standard_fix: bool,
    /// The slots given a set or image whose graphics stay as the new pack has them: "N,N" or "all" (every such
    /// slot).
    pub no_gfx: Option<String>,
    /// Make Darksoft's changes for his BIOS in the sets written. On by default.
    pub ultrabios: bool,
    /// The sum bytes of the SIMM check for the sets written. On by default.
    pub sums: bool,
    /// The sum byte of SIMM 1: false "table", true "darksoft".
    pub simm1_darksoft: bool,
    /// Work on this graphics file only, when the pack has several of a SIMM.
    pub gfx_variant: Option<String>,
    /// Also write the cps3-nos files of the new pack into this folder.
    pub nos: Option<String>,
    /// Really make the pack (without it: only the plan).
    pub write: bool,
    /// A folder with the patch files; None: the ones built in.
    pub patches: Option<String>,
}

impl Default for SlotsArgs {
    fn default() -> Self {
        SlotsArgs {
            out: String::new(),
            pack: None,
            slot: Vec::new(),
            widescreen: None,
            makoto_fix: None,
            game: Vec::new(),
            rev: Vec::new(),
            standard_fix: true,
            no_gfx: None,
            ultrabios: true,
            sums: true,
            simm1_darksoft: false,
            gfx_variant: None,
            nos: None,
            write: false,
            patches: None,
        }
    }
}

/// ("fits" | "applied" | "no", the label of that patch): the first patch that fits the plain program, or that is
/// in it already.
fn fit_state(plain: &[u8], patches: &[Patch]) -> (State, Option<&'static str>) {
    for p in patches {
        match patch_state(plain, &p.runs).0 {
            State::Fits => return (State::Fits, Some(p.label)),
            State::Applied => return (State::Applied, Some(p.label)),
            State::No => {}
        }
    }
    (State::No, None)
}

/// The Makoto fix as the plan sees a slot: as `Makoto`, or put in by Darksoft's changes for his BIOS.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum SlotMakoto {
    Is(Makoto),
    ByDarksoft,
}

/// What `slot_source` found: the text, the fit_state, the Makoto fix.
type SlotFound = (String, (State, Option<&'static str>), SlotMakoto);

/// (what a set or plain image named with --slot is, its fit_state, its Makoto fix). Read before anything is
/// written, so that a source that cannot go in stops the run while the new pack is still unmade. The patch is
/// judged as the write judges it: on the program with Darksoft's changes made when they are asked for.
fn slot_source(
    src: &str,
    given: Option<&str>,
    rev: Option<&str>,
    ultrabios: bool,
    patches: &[Patch],
) -> Result<SlotFound, String> {
    let path = Path::new(src);
    let (stored, key, name, text) = if path.is_file() && !is_zip(path) {
        let size = std::fs::metadata(path).map_err(|e| io_error(path, e))?.len();
        if size != SIMM as u64 && size != 2 * SIMM as u64 {
            return Err(format!(
                "--slot: {src}: a plain program image is 8 or 16 MB; or give a MAME set (.zip or folder)"
            ));
        }
        let stored = std::fs::read(path).map_err(|e| io_error(path, e))?;
        let of = given.and_then(game).map(|g| format!(" of {}", g.title)).unwrap_or_default();
        (stored, Key::Plain, given.map(str::to_string), format!("a plain program image{of}"))
    } else if crate::unicd::is_unicd(path) {
        let (stored, _, found) = crate::unicd::read_unicd(src)?;
        let name = given.or(found).map(str::to_string);
        let text = format!("a game folder of a UniCD image: {}", bank_name(&stored, patches).0);
        if name.as_deref() == Some("sfiii2") {
            return Ok((
                format!("{text}; 2nd Impact has a wide screen setting of its own"),
                (State::No, None),
                SlotMakoto::Is(Makoto::No),
            ));
        }
        (stored, Key::Plain, name, text)
    } else {
        // its "chips:" line belongs to the write, not the plan
        let (pre, stored) = read_set(src, rev, &mut |_: &str| {}).map_err(|e| {
            if e.contains("--rev") {
                format!("{e}\nin slots, --rev is written N=TEXT for slot N (as --rev 3=990608)")
            } else {
                e
            }
        })?;
        let name = given.map(str::to_string).unwrap_or_else(|| pre.clone());
        let Some(g) = game(&name) else {
            let all: Vec<&str> = GAMES.iter().map(|g| g.name).collect();
            return Err(format!(
                "--slot: {src}: chips named \"{pre}\": not a game this knows; say which with --game N=NAME ({})",
                all.join(", ")
            ));
        };
        let text = match official_name(&stored) {
            Some(known) => format!("{known}, the official program"),
            None => format!("{}, not an official program this knows by checksum", g.title),
        };
        let Some((k1, k2)) = g.key.filter(|_| g.name != "sfiii2") else {
            return Ok((
                format!("{text}; 2nd Impact has a wide screen setting of its own"),
                (State::No, None),
                SlotMakoto::Is(Makoto::No),
            ));
        };
        (stored, Key::Game(k1, k2), Some(name), text)
    };
    let before = makoto_state(&as_plain(&stored, key));
    let stored = if ultrabios {
        let (changes, _) = darksoft_changes(name.as_deref(), &as_plain(&stored, key));
        with_changes(stored, key, &changes)?
    } else {
        stored
    };
    let plain = as_plain(&stored, key);
    let after = makoto_state(&plain);
    let makoto =
        if (before, after) == (Makoto::Fits, Makoto::Applied) { SlotMakoto::ByDarksoft } else { SlotMakoto::Is(after) };
    Ok((text, fit_state(&plain, patches), makoto))
}

/// Stop unless every file of the pack is there and has its size: checked before anything is written.
fn check_pack(pack: &str) -> Result<(), String> {
    if !Path::new(pack).join("SIMM 1-2").is_dir() {
        return Err(format!("{pack}: not a Darksoft pack folder (it holds no \"SIMM 1-2\")"));
    }
    for (sub, stem, size) in pack_files() {
        let d = Path::new(pack).join(&sub);
        let names = bin_files(&d, &stem);
        if names.is_empty() {
            return Err(format!("{}: no file {stem}*.bin; not a whole Darksoft pack", d.display()));
        }
        if names.len() > 1 && !sub.starts_with("SIMM 3-6") {
            return Err(format!(
                "{}: {} files {stem}*.bin ({}); a program SIMM is one file",
                d.display(),
                names.len(),
                names.join(", ")
            ));
        }
        for name in names {
            let path = d.join(&name);
            let got = std::fs::metadata(&path).map_err(|e| io_error(&path, e))?.len();
            if got != size {
                return Err(format!(
                    "{}: {got} bytes; a Darksoft file of this SIMM is {} MB",
                    path.display(),
                    size >> 20
                ));
            }
        }
    }
    Ok(())
}

/// A folder that is there and holds something (or is not a folder at all).
fn not_empty(folder: &str) -> bool {
    let p = Path::new(folder);
    p.exists() && (!p.is_dir() || std::fs::read_dir(p).map(|mut r| r.next().is_some()).unwrap_or(true))
}

/// A new Darksoft pack with the game of your choice in each slot (bank): banks of a pack, and your own sets.
/// Without `write` only the plan is printed. The pack given with `pack` is only read.
///
/// Everything that can stop the run is checked before the new pack is made: the sources, the patches asked for,
/// the pack's files and their sizes, and that --out and --nos are new or empty folders.
pub fn cmd_slots(a: &SlotsArgs, log: Log) -> Result<(), String> {
    let pack = a.pack.as_deref().filter(|p| !p.is_empty());
    let nos = a.nos.as_deref().filter(|p| !p.is_empty());
    let mut plan: BTreeMap<usize, Source> = BTreeMap::new();
    let mut games: BTreeMap<usize, String> = BTreeMap::new();
    for item in &a.slot {
        let (n, src) = item.split_once('=').unwrap_or((item.as_str(), ""));
        let slot = match digits(n) {
            Some(slot) if item.contains('=') && slot < NBANK && !src.is_empty() => slot,
            _ => {
                return Err(format!(
                    "--slot {item}: write it as N=SOURCE, N from 0 to 7, SOURCE a set, a plain image, or bank:K"
                ));
            }
        };
        if plan.contains_key(&slot) {
            return Err(format!("--slot {n} is given twice"));
        }
        let source = if let Some(k) = src.strip_prefix("bank:") {
            let Some(k) = digits(k).filter(|&k| k < NBANK) else {
                return Err(format!("--slot {item}: bank:K takes a bank number from 0 to 7"));
            };
            if pack.is_none() {
                return Err(format!(
                    "--slot {item}: bank:K is a bank of the pack given with --pack, and there is none"
                ));
            }
            Source::Bank(k)
        } else if !Path::new(src).exists() {
            return Err(format!("--slot {item}: {src} is not there"));
        } else {
            Source::File(src.to_string())
        };
        plan.insert(slot, source);
    }
    for item in &a.game {
        let (n, g) = item.split_once('=').unwrap_or((item.as_str(), ""));
        match digits(n) {
            Some(slot)
                if item.contains('=')
                    && matches!(plan.get(&slot), Some(Source::File(_)))
                    && GAMES.iter().any(|x| x.name == g) =>
            {
                games.insert(slot, g.to_string());
            }
            _ => {
                let mut names: Vec<&str> = GAMES.iter().map(|x| x.name).collect();
                names.sort_unstable();
                return Err(format!(
                    "--game {item}: write it as N=NAME for a slot given a set or a plain image with --slot ({})",
                    names.join(", ")
                ));
            }
        }
    }
    let mut revs: BTreeMap<usize, String> = BTreeMap::new();
    for item in &a.rev {
        let (n, r) = item.split_once('=').unwrap_or((item.as_str(), ""));
        match digits(n) {
            Some(slot) if item.contains('=') && matches!(plan.get(&slot), Some(Source::File(_))) && !r.is_empty() => {
                revs.insert(slot, r.to_string());
            }
            _ => {
                return Err(format!(
                    "--rev {item}: write it as N=TEXT for a slot given a set with --slot (TEXT: a part of the \
                     revision in the chip names, as with --rev of table)"
                ));
            }
        }
    }
    let wide_all = a.widescreen.as_deref() == Some("all");
    let mut wide_slots = slot_numbers(a.widescreen.as_deref(), "--widescreen")?;
    let fix_all = a.makoto_fix.as_deref() == Some("all");
    let mut fix_slots = slot_numbers(a.makoto_fix.as_deref(), "--makoto-fix")?;
    // slots that hold Darksoft's Standard file of 2nd Impact: corrected
    let mut std_fix: BTreeSet<usize> = BTreeSet::new();
    // slots that --widescreen or --makoto-fix alone name: the pack's own bank, changed
    let mut own: BTreeSet<usize> = BTreeSet::new();
    for (what, slots, every) in [("--widescreen", &wide_slots, wide_all), ("--makoto-fix", &fix_slots, fix_all)] {
        let unplanned: Vec<usize> = slots.iter().copied().filter(|n| !plan.contains_key(n)).collect();
        for n in unplanned {
            if pack.is_some() {
                plan.insert(n, Source::Bank(n));
                own.insert(n);
            } else if !every {
                return Err(format!(
                    "{what} {n}: slot {n} takes nothing (no --slot {n}=..., and no --pack to keep its bank from)"
                ));
            }
        }
    }
    if plan.is_empty() {
        return Err("nothing to do: give at least one --slot N=SOURCE".to_string());
    }
    let mut keep_gfx = slot_numbers(a.no_gfx.as_deref(), "--no-gfx")?;
    if a.no_gfx.as_deref() == Some("all") {
        keep_gfx.retain(|n| matches!(plan.get(n), Some(Source::File(_))));
    }
    for &n in &keep_gfx {
        if !matches!(plan.get(&n), Some(Source::File(_))) {
            return Err(format!(
                "--no-gfx {n}: slot {n} is not given a set or a plain image (a bank is copied with its graphics)"
            ));
        }
    }
    if let Some(pack) = pack {
        if !Path::new(pack).join("SIMM 1-2").is_dir() {
            return Err(format!("{pack}: not a Darksoft pack folder (it holds no \"SIMM 1-2\")"));
        }
        if real_path(pack) == real_path(&a.out) {
            return Err(
                "--out is the pack itself: the result is always a new folder, and the pack is only read".to_string()
            );
        }
    }
    for (what, folder) in [("--out", Some(a.out.as_str())), ("--nos", nos)] {
        if let Some(folder) = folder.filter(|f| !f.is_empty())
            && not_empty(folder)
        {
            return Err(format!(
                "{what} {folder} is there already and not empty: name a new folder, nothing is overwritten"
            ));
        }
    }
    if let Some(nos) = nos
        && real_path(nos) == real_path(&a.out)
    {
        return Err("--nos is the same folder as --out: the cps3-nos files go into a folder of their own".to_string());
    }
    if let Some(pack) = pack {
        check_pack(pack)?;
    }
    let patches = patches_or_none(a.patches.as_deref())?;
    log(&format!(
        "the new pack: {}, with",
        match pack {
            Some(pack) => format!("a copy of {pack}"),
            None => "eight empty banks".to_string(),
        }
    ));
    for n in 0..NBANK {
        let want = wide_slots.contains(&n);
        let (text, state, mstate, mut line) = match plan.get(&n) {
            None => {
                if let Some(pack) = pack
                    && a.standard_fix
                {
                    let std_img = pack_program_read(pack, n, "Standard")?;
                    if standard_fix_fits(&std_img) {
                        log(&format!(
                            "  slot {n}: as the pack has it ({}){STD_FIX_NOTE}",
                            bank_name(&std_img, &patches).0
                        ));
                        plan.insert(n, Source::Bank(n));
                        std_fix.insert(n);
                        continue;
                    }
                }
                log(&format!("  slot {n}: {}", if pack.is_some() { "as the pack has it" } else { "empty" }));
                continue;
            }
            Some(Source::Bank(src)) => {
                let std_img = pack_program_read(pack.unwrap_or(""), *src, "Standard")?;
                let (text, _) = bank_name(&std_img, &patches);
                let (state, _) = fit_state(&std_img, &patches);
                let line = format!("  slot {n}: bank {src} of the pack ({text})");
                if a.standard_fix && standard_fix_fits(&std_img) {
                    std_fix.insert(n);
                }
                (text, state, SlotMakoto::Is(makoto_state(&std_img)), line)
            }
            Some(Source::File(src)) => {
                let (text, (state, label), mstate) = slot_source(
                    src,
                    games.get(&n).map(String::as_str),
                    revs.get(&n).map(String::as_str),
                    a.ultrabios,
                    &patches,
                )?;
                let fits = match (state, label) {
                    (State::Fits, Some(label)) => format!("; the patch for {label} fits"),
                    _ => String::new(),
                };
                let line = format!("  slot {n}: {src} ({text}{fits})");
                (text, state, mstate, line)
            }
        };
        let mut note = String::new();
        let mut puts: Vec<&str> = Vec::new();
        if want && state == State::Fits {
            puts.push("the widescreen patch");
        } else if want {
            wide_slots.remove(&n);
            if state == State::Applied {
                note.push_str("; the widescreen patch is in it already");
            } else if wide_all {
                note.push_str("; no widescreen patch fits it");
            } else {
                return Err(format!(
                    "{}\n--widescreen {n}: no widescreen patch fits that program; nothing written",
                    line.trim()
                ));
            }
        }
        let fix = fix_slots.contains(&n);
        match mstate {
            // his changes for his BIOS put it in, asked for or not
            SlotMakoto::ByDarksoft => {
                fix_slots.remove(&n);
                note.push_str("; Darksoft's changes put in his Makoto fix");
            }
            SlotMakoto::Is(Makoto::Fits) if fix => puts.insert(0, "Darksoft's Makoto fix"),
            SlotMakoto::Is(m) if fix => {
                fix_slots.remove(&n);
                if m == Makoto::Applied {
                    note.push_str("; the Makoto fix is in it already");
                } else if !fix_all {
                    return Err(format!(
                        "{}\n--makoto-fix {n}: the Makoto fix is for 3rd Strike 990512, and that program is not that \
                         one; nothing written",
                        line.trim()
                    ));
                }
            }
            SlotMakoto::Is(_) => {}
        }
        if !puts.is_empty() {
            line.push_str(&format!(", with {} put in", puts.join(" and ")));
        }
        if std_fix.contains(&n) {
            note.push_str(STD_FIX_NOTE);
        }
        line.push_str(&note);
        if own.contains(&n) && !wide_slots.contains(&n) && !fix_slots.contains(&n) && !std_fix.contains(&n) {
            // the pack's own bank, and nothing to put into it
            log(&format!("  slot {n}: as the pack has it ({text}){note}"));
            plan.remove(&n);
            continue;
        }
        let keep = if keep_gfx.contains(&n) { "; its graphics left as the pack has them (--no-gfx)" } else { "" };
        log(&format!("{line}{keep}"));
    }
    if plan.is_empty() {
        return Err("nothing to do: no slot changes".to_string());
    }
    if !a.write {
        log(&format!(
            "nothing written (no --write). With --write, {} is made{}.",
            a.out,
            match nos {
                Some(nos) => format!(", and the cps3-nos files in {nos}"),
                None => String::new(),
            }
        ));
        return Ok(());
    }
    new_pack(pack, &a.out)?;
    log(&format!("{}: {}", a.out, if pack.is_some() { "the pack copied" } else { "an empty pack made" }));
    let planned = Planned {
        plan: &plan,
        games: &games,
        revs: &revs,
        wide_slots: &wide_slots,
        fix_slots: &fix_slots,
        std_fix: &std_fix,
        keep_gfx: &keep_gfx,
    };
    write_slots(a, pack, &planned, log).map_err(|e| {
        format!(
            "{e}\n{}: left unfinished by the error above; delete that folder before the next try (the pack you \
             started from is only read)",
            a.out
        )
    })?;
    log(&format!("{}: done. Its banks now:", a.out));
    cmd_pack_list(&PackListArgs { pack: a.out.clone(), patches: a.patches.clone() }, log)?;
    if let Some(nos) = nos {
        cmd_to_nos(&ToNosArgs { pack: a.out.clone(), out: nos.to_string() }, log).map_err(|e| {
            format!(
                "{e}\n{nos}: the cps3-nos files are unfinished; delete that folder and run to-nos on {} (the new pack \
                 itself is complete)",
                a.out
            )
        })?;
    }
    Ok(())
}

/// What the plan of slots settled, for the writing part.
struct Planned<'a> {
    plan: &'a BTreeMap<usize, Source>,
    games: &'a BTreeMap<usize, String>,
    revs: &'a BTreeMap<usize, String>,
    wide_slots: &'a BTreeSet<usize>,
    fix_slots: &'a BTreeSet<usize>,
    std_fix: &'a BTreeSet<usize>,
    keep_gfx: &'a BTreeSet<usize>,
}

/// The writing part of slots: each planned slot into the new pack `a.out`.
fn write_slots(a: &SlotsArgs, pack: Option<&str>, planned: &Planned, log: Log) -> Result<(), String> {
    let Planned { plan, games, revs, wide_slots, fix_slots, std_fix, keep_gfx } = *planned;
    let changed = |n: usize| wide_slots.contains(&n) || fix_slots.contains(&n);
    let variants: Vec<Option<String>> = match &a.gfx_variant {
        Some(v) => vec![Some(v.clone())],
        None => gfx_variants(&a.out),
    };
    let to_darksoft = |source: String, n: usize| ToDarksoftArgs {
        source,
        image: None,
        key0: false,
        pack: a.out.clone(),
        bank: n as i64,
        game: None,
        rev: None,
        ultrabios: None,
        sums: a.sums,
        simm1_darksoft: a.simm1_darksoft,
        widescreen: wide_slots.contains(&n),
        makoto_fix: fix_slots.contains(&n),
        patches: a.patches.clone(),
        gfx: None,
        no_gfx: true,
        gfx_variant: variants[0].clone(),
        write: true,
        entry: Vec::new(),
        code: Vec::new(),
        data: Vec::new(),
    };
    for (&n, src) in plan {
        log(&format!("== slot {n}"));
        match src {
            Source::Bank(src) => {
                let source_pack = pack.unwrap_or("");
                if *src != n {
                    for v in &variants {
                        cmd_copy_bank(
                            &CopyBankArgs {
                                source: source_pack.to_string(),
                                pack: a.out.clone(),
                                bank: src.to_string(),
                                to_bank: Some(n as i64),
                                no_gfx: false,
                                gfx_variant: v.clone(),
                                to_gfx_variant: None,
                                write: true,
                            },
                            log,
                        )?;
                    }
                } else if !changed(n) && !std_fix.contains(&n) {
                    log(&format!("bank {n} is the pack's own already: nothing to do"));
                }
                if std_fix.contains(&n) {
                    log(
                        "Darksoft's Standard SH2 file of 2nd Impact leaves instructions encrypted: the Standard program \
                         is made anew from the bank's Custom program (the official program with his changes)",
                    );
                    let image = pack_program_read(source_pack, *src, "Custom")?;
                    let args = ToDarksoftArgs {
                        image: Some(image),
                        key0: true,
                        widescreen: false,
                        makoto_fix: false,
                        ..to_darksoft(format!("bank {src} of the pack"), n)
                    };
                    cmd_to_darksoft(&args, log)?;
                }
                if changed(n) {
                    // a bank of a pack is taken as it is: Darksoft's changes are in it or not, as the pack has them
                    let what: Vec<&str> = [
                        ("Darksoft's Makoto fix", fix_slots.contains(&n)),
                        ("the widescreen patch", wide_slots.contains(&n)),
                    ]
                    .iter()
                    .filter(|(_, on)| *on)
                    .map(|(w, _)| *w)
                    .collect();
                    log(&format!(
                        "a bank of a pack is taken as it is (Darksoft's changes as the pack has them): only {} and \
                         the sum bytes change",
                        what.join(" and ")
                    ));
                    let image = pack_program_read(source_pack, *src, "Standard")?;
                    let args =
                        ToDarksoftArgs { image: Some(image), ..to_darksoft(format!("bank {src} of the pack"), n) };
                    cmd_to_darksoft(&args, log)?;
                }
            }
            Source::File(src) => {
                let keep = keep_gfx.contains(&n);
                let args = ToDarksoftArgs {
                    game: games.get(&n).cloned(),
                    rev: revs.get(&n).cloned(),
                    ultrabios: Some(a.ultrabios),
                    no_gfx: keep,
                    ..to_darksoft(src.clone(), n)
                };
                cmd_to_darksoft(&args, log)?;
                if !keep && variants.len() > 1 {
                    // the pack's other graphics file of that SIMM: the same game
                    let gfx = pack_gfx_read(&a.out, n, variants[0].as_deref())?;
                    for v in &variants[1..] {
                        pack_gfx_write(&a.out, n, v.as_deref(), &gfx)?;
                    }
                    let others: Vec<&str> = variants[1..]
                        .iter()
                        .map(|v| v.as_deref().filter(|s| !s.is_empty()).unwrap_or("no suffix"))
                        .collect();
                    log(&format!(
                        "bank {n}: the same graphics written into the pack's other file(s) of that SIMM ({})",
                        others.join(", ")
                    ));
                }
            }
        }
    }
    Ok(())
}

/// One file of a cps3-nos kit: its name, what it is, and where its contents come from.
struct NosFile {
    name: String,
    what: String,
    from: NosSource,
}

enum NosSource {
    /// A program SIMM (1 or 2) of the "Standard" or "Custom" files, bank after bank.
    Program(&'static str, usize),
    /// A graphics file of the pack.
    Graphics(PathBuf),
}

/// The cps3-nos files of a pack.
///
/// A cps3-nos kit (github.com/herzmx/cps3-nos) holds eight games as a Darksoft kit does, in files that are the
/// SIMMs' contents in plain order, game after game: NOS10 and NOS20 are the two program SIMMs (8 MB per game, the
/// bytes as the CPU reads them), NOS30 to NOS60 the graphics SIMMs (16 MB per game, as on the game's CD). A
/// Darksoft program file pair holds the same words split into two 16-bit halves (U9, U10) with the bytes swapped;
/// a Darksoft graphics file holds each game's four 4 MB quarters in reverse order with the bytes swapped.
fn nos_files(pack: &str) -> Result<Vec<NosFile>, String> {
    let mut out = Vec::new();
    for kind in ["Standard", "Custom"] {
        for simm in 1..=2usize {
            out.push(NosFile {
                name: format!("NOS{simm}0_{kind}"),
                what: format!("program SIMM {simm}, {kind} SH2"),
                from: NosSource::Program(kind, simm),
            });
        }
    }
    let d = Path::new(pack).join("SIMM 3-6");
    for n in 3..=6 {
        let stem = format!("SIMM{n}_Final");
        let fs = bin_files(&d, &stem);
        if fs.is_empty() {
            return Err(format!("{}: no file {stem}*.bin", d.display()));
        }
        for name in fs {
            out.push(NosFile {
                name: format!("NOS{n}0{}", suffix(&name, &stem)),
                what: format!("graphics SIMM {n}, from {name}"),
                from: NosSource::Graphics(d.join(&name)),
            });
        }
    }
    Ok(out)
}

/// One bank of a Darksoft graphics file in the kit's order: the four quarters in reverse order, every byte pair
/// swapped.
fn nos_graphics(bank: &[u8]) -> Vec<u8> {
    let quarter = bank.len() / 4;
    let mut out = Vec::with_capacity(bank.len());
    for q in (0..4).rev() {
        for pair in bank[q * quarter..(q + 1) * quarter].as_chunks::<2>().0 {
            out.extend_from_slice(&[pair[1], pair[0]]);
        }
    }
    out
}

#[derive(Default, Clone, PartialEq, Eq, Debug)]
pub struct ToNosArgs {
    /// The folder that holds "SIMM 1-2" and "SIMM 3-6".
    pub pack: String,
    /// The folder to write the NOS files into.
    pub out: String,
}

/// The files a cps3-nos kit is written with (NOS10 to NOS60), from a Darksoft pack. Nothing is overwritten.
pub fn cmd_to_nos(a: &ToNosArgs, log: Log) -> Result<(), String> {
    // every file there with its size, before any NOS file is begun
    check_pack(&a.pack)?;
    let files = nos_files(&a.pack)?;
    let out = Path::new(&a.out);
    let there: Vec<&str> = files.iter().filter(|f| out.join(&f.name).exists()).map(|f| f.name.as_str()).collect();
    if !there.is_empty() {
        return Err(format!(
            "{} holds {} already: name another folder, nothing is overwritten",
            a.out,
            there.join(", ")
        ));
    }
    std::fs::create_dir_all(out).map_err(|e| io_error(out, e))?;
    log(&format!("cps3-nos files of {}: its eight banks as the kit's eight games, in the same order", a.pack));
    for f in &files {
        let path = out.join(&f.name);
        let mut file = std::fs::File::create(&path).map_err(|e| io_error(&path, e))?;
        let mut size = 0u64;
        let mut hash = Sha256::new();
        let mut put = |part: &[u8]| -> Result<(), String> {
            file.write_all(part).map_err(|e| io_error(&path, e))?;
            hash.update(part);
            size += part.len() as u64;
            Ok(())
        };
        match &f.from {
            NosSource::Program(kind, simm) => {
                for bank in 0..NBANK {
                    let image = pack_program_read(&a.pack, bank, kind)?;
                    let lo = ((simm - 1) * SIMM).min(image.len());
                    put(&image[lo..(simm * SIMM).min(image.len())])?;
                }
            }
            NosSource::Graphics(from) => {
                let mut src = std::fs::File::open(from).map_err(|e| io_error(from, e))?;
                if src.metadata().map_err(|e| io_error(from, e))?.len() != (NBANK * GFX_BANK) as u64 {
                    return Err(format!("{}: not a Darksoft graphics file (128 MB)", from.display()));
                }
                let mut bank = vec![0u8; GFX_BANK];
                for k in 0..NBANK {
                    src.seek(SeekFrom::Start((k * GFX_BANK) as u64)).map_err(|e| io_error(from, e))?;
                    src.read_exact(&mut bank).map_err(|e| io_error(from, e))?;
                    put(&nos_graphics(&bank))?;
                }
            }
        }
        let hex: String = hash.finalize().iter().take(8).map(|b| format!("{b:02x}")).collect();
        log(&format!("  {}: {}, {} MB, sha256 {hex}", f.name, f.what, size / 0x10_0000));
    }
    log(&format!(
        "written: {} files in {}. Of the program files write the Standard ones or the Custom ones, by the CPU of the \
         cartridge, as with a Darksoft pack.",
        files.len(),
        a.out
    ));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slot_lists() {
        assert!(slot_numbers(None, "--widescreen").unwrap().is_empty());
        assert_eq!(slot_numbers(Some("all"), "x").unwrap().len(), 8);
        assert_eq!(slot_numbers(Some("5,0,5"), "x").unwrap().into_iter().collect::<Vec<_>>(), vec![0, 5]);
        assert_eq!(
            slot_numbers(Some("3,8"), "--no-gfx"),
            Err("--no-gfx: slot numbers 0 to 7 with commas between them, or \"all\" (got \"3,8\")".to_string())
        );
        assert!(slot_numbers(Some(""), "x").is_err());
        assert!(slot_numbers(Some("1, 2"), "x").is_err());
    }

    #[test]
    fn names_of_banks_without_a_pack() {
        // an empty bank, all FF or all 00
        assert_eq!(bank_name(&vec![0xFFu8; 2 * SIMM], &[]), ("empty".to_string(), false));
        assert_eq!(bank_name(&vec![0u8; 2 * SIMM], &[]), ("empty".to_string(), false));
        // a program that nothing names
        let mut img = vec![0u8; 2 * SIMM];
        img[100] = 1;
        assert_eq!(bank_name(&img, &[]), ("a program this tool has no name for".to_string(), false));
        // by its title text: 3rd Strike still holds 2nd Impact's title, so its own comes first
        img[0x2000..0x201B].copy_from_slice(b"STREET FIGHTER $ 2ND IMPACT");
        assert_eq!(
            bank_name(&img, &[]).0,
            "Street Fighter III 2nd Impact (by its title text; not a version this tool knows by checksum)"
        );
        img[SIMM + 5..SIMM + 15].copy_from_slice(b"3rd STRIKE");
        assert!(bank_name(&img, &[]).0.starts_with("Street Fighter III 3rd Strike (by its title text"));
    }

    #[test]
    fn graphics_in_the_order_of_the_other_kit() {
        // four quarters of four bytes: the quarters in reverse order, every byte pair swapped
        let bank: Vec<u8> = (0..16).collect();
        assert_eq!(nos_graphics(&bank), vec![13, 12, 15, 14, 9, 8, 11, 10, 5, 4, 7, 6, 1, 0, 3, 2]);
    }

    #[test]
    fn the_plan_is_checked_before_anything_is_made() {
        let run = |a: SlotsArgs| cmd_slots(&a, &mut |_: &str| {});
        let here = env!("CARGO_MANIFEST_DIR");
        let slot =
            |s: &str| SlotsArgs { out: "/no/such/out".to_string(), slot: vec![s.to_string()], ..Default::default() };
        assert_eq!(run(SlotsArgs::default()), Err("nothing to do: give at least one --slot N=SOURCE".to_string()));
        assert!(run(slot("8=x")).unwrap_err().starts_with("--slot 8=x: write it as N=SOURCE"));
        assert!(run(slot("3")).unwrap_err().starts_with("--slot 3: write it as N=SOURCE"));
        assert_eq!(run(slot("3=bank:9")), Err("--slot 3=bank:9: bank:K takes a bank number from 0 to 7".to_string()));
        assert_eq!(
            run(slot("3=bank:5")),
            Err("--slot 3=bank:5: bank:K is a bank of the pack given with --pack, and there is none".to_string())
        );
        assert_eq!(
            run(slot("3=/no/such/set.zip")),
            Err("--slot 3=/no/such/set.zip: /no/such/set.zip is not there".to_string())
        );
        let twice = SlotsArgs {
            out: "/no/such/out".to_string(),
            slot: vec![format!("3={here}/LICENSE"), format!("3={here}/README.md")],
            ..Default::default()
        };
        assert_eq!(run(twice), Err("--slot 3 is given twice".to_string()));
        // a folder that is there and not empty is never written into
        let full = SlotsArgs { out: here.to_string(), slot: vec![format!("3={here}/LICENSE")], ..Default::default() };
        assert_eq!(
            run(full),
            Err(format!("--out {here} is there already and not empty: name a new folder, nothing is overwritten"))
        );
        // --widescreen alone names the pack's own bank: without a pack that is nothing ("all" then takes nothing)
        let wide = |w: &str| SlotsArgs {
            out: "/no/such/out".to_string(),
            widescreen: Some(w.to_string()),
            ..Default::default()
        };
        assert_eq!(
            run(wide("3")),
            Err("--widescreen 3: slot 3 takes nothing (no --slot 3=..., and no --pack to keep its bank from)"
                .to_string())
        );
        assert_eq!(run(wide("all")), Err("nothing to do: give at least one --slot N=SOURCE".to_string()));
        // --no-gfx and --game only for a slot given a set or an image
        let set = format!("3={here}/LICENSE");
        let no_gfx = SlotsArgs { no_gfx: Some("2".to_string()), ..slot(&set) };
        assert_eq!(
            run(no_gfx),
            Err("--no-gfx 2: slot 2 is not given a set or a plain image (a bank is copied with its graphics)"
                .to_string())
        );
        let game = SlotsArgs { game: vec!["2=sfiii3".to_string()], ..slot(&set) };
        assert!(run(game).unwrap_err().starts_with("--game 2=sfiii3: write it as N=NAME for a slot given a set"));
        // the NOS files go into a folder of their own
        let same = SlotsArgs { nos: Some("/no/such/out".to_string()), ..slot(&set) };
        assert_eq!(
            run(same),
            Err("--nos is the same folder as --out: the cps3-nos files go into a folder of their own".to_string())
        );
        // a source that cannot go in stops the plan: a "plain image" of the wrong size
        assert_eq!(
            run(slot(&set)),
            Err(format!(
                "--slot: {here}/LICENSE: a plain program image is 8 or 16 MB; or give a MAME set (.zip or folder)"
            ))
        );
        // the defaults: Darksoft's changes and the sum bytes on, nothing written
        let d = SlotsArgs::default();
        assert!(d.ultrabios && d.sums && !d.write && !d.simm1_darksoft);
    }
}
