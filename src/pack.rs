//! The commands `from-darksoft` and `to-darksoft`: one bank of a Darksoft UltraSIMM pack taken apart, and a set or
//! a program written into a bank (port of the pack functions of tools/cps3table.py).
//!
//! The files of a pack:
//!
//! * `SIMM 1-2/<Standard|Custom> SH2/SIMM<1|2>_Jumper_<U9|U10>_<kind>SH2*.bin`: 32 MB each, 8 banks of 4 MB. A
//!   big-endian program word is (U9 halfword << 16) | U10 halfword, both stored little-endian.
//! * `SIMM 3-6/SIMM<n>_Final*.bin`: 128 MB each, 8 banks of 16 MB; MAME's chip simm<n>.<i> is every other byte of
//!   the bank (the odd bytes for even i, the even bytes for odd i), starting (3 - i / 2) * 2 MB into that lane.
//!
//! `to-darksoft` with `write` set changes the pack's files in place: only the bytes of the one bank are written,
//! the files are never created, truncated or resized. Give it a COPY of the pack.

use crate::crypt::mask_table;
use crate::kit::{GFX_SUM_BYTE, fix_program_sums, simm_sum};
use crate::sh2map::BASE;
use crate::table::{GAMES, Key, Log, SetFiles, analyze_image, be16, bytes_of, game, parse_hints, read_file, read_set};
use crate::widescreen::{identify, widescreen};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

pub const NBANK: usize = 8;
/// Bytes of one bank in a graphics file.
const GFX_BANK: u64 = 0x100_0000;
/// Bytes of one MAME chip.
const CHIP: usize = 0x20_0000;
/// Program bytes of one SIMM.
const SIMM: usize = 0x80_0000;

/// A graphics chip: (SIMM 3-6, chip 0-7).
pub type ChipId = (u8, u8);
/// Chips in the order they were first met; a chip met again replaces the earlier one in its place.
pub type Chips = Vec<(ChipId, Vec<u8>)>;

fn io_error(path: &Path, e: std::io::Error) -> String {
    format!("{}: {e}", path.display())
}

/// The names in `dir` that start with `stem` and end in ".bin", sorted.
pub(crate) fn bin_files(dir: &Path, stem: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    if dir.is_dir()
        && let Ok(rd) = std::fs::read_dir(dir)
    {
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            if name.starts_with(stem) && name.ends_with(".bin") {
                out.push(name);
            }
        }
    }
    out.sort();
    out
}

/// What a file name has between the stem and ".bin".
pub(crate) fn suffix<'a>(name: &'a str, stem: &str) -> &'a str {
    name.get(stem.len()..name.len().saturating_sub(4)).unwrap_or("")
}

/// The file `<pack>/<sub>/<stem>*.bin`; packs add suffixes to changed files (..._WarzardFIX.bin).
pub fn pack_file(pack: &str, sub: &str, stem: &str, variant: Option<&str>) -> Result<PathBuf, String> {
    let d = Path::new(pack).join(sub);
    let mut fs = bin_files(&d, stem);
    if let Some(v) = variant {
        fs.retain(|f| suffix(f, stem) == v);
    }
    if fs.len() != 1 {
        return Err(format!(
            "{}: expected one file {stem}*.bin{}, found {} ({}){}",
            d.display(),
            match variant {
                Some(v) if !v.is_empty() => format!(" with the suffix \"{v}\""),
                _ => String::new(),
            },
            fs.len(),
            if fs.is_empty() { "none".to_string() } else { fs.join(", ") },
            if fs.len() > 1 {
                "; say which with --gfx-variant (the part of the name after \"Final\", \"\" for none)"
            } else {
                ""
            }
        ));
    }
    Ok(d.join(&fs[0]))
}

/// One of the four program files of a kind ("Standard", "Custom") and the number of halfwords it holds per bank.
fn program_file(pack: &str, simm: usize, u: &str, kind: &str) -> Result<(PathBuf, u64), String> {
    let path = pack_file(pack, &format!("SIMM 1-2/{kind} SH2"), &format!("SIMM{simm}_Jumper_{u}_{kind}SH2"), None)?;
    let size = std::fs::metadata(&path).map_err(|e| io_error(&path, e))?.len();
    let halfwords = size / 2;
    if size == 0 || size % 2 != 0 || !halfwords.is_multiple_of(NBANK as u64) {
        return Err(format!("{}: not a Darksoft program file", path.display()));
    }
    Ok((path, halfwords / NBANK as u64))
}

/// The two files of one program SIMM, U9 and U10, and the halfwords per bank.
fn program_pair(pack: &str, simm: usize, kind: &str) -> Result<(PathBuf, PathBuf, u64), String> {
    let (u9, per) = program_file(pack, simm, "U9", kind)?;
    let (u10, per10) = program_file(pack, simm, "U10", kind)?;
    if per10 != per {
        return Err(format!("{}: not the size of its U9 file", u10.display()));
    }
    Ok((u9, u10, per))
}

fn read_at(path: &Path, offset: u64, len: usize) -> Result<Vec<u8>, String> {
    let mut f = File::open(path).map_err(|e| io_error(path, e))?;
    f.seek(SeekFrom::Start(offset)).map_err(|e| io_error(path, e))?;
    let mut out = vec![0u8; len];
    f.read_exact(&mut out).map_err(|e| io_error(path, e))?;
    Ok(out)
}

/// Overwrite `bytes.len()` bytes of an existing file at `offset`. The file is never created, truncated or grown.
fn write_at(path: &Path, offset: u64, bytes: &[u8]) -> Result<(), String> {
    let mut f = std::fs::OpenOptions::new().read(true).write(true).open(path).map_err(|e| io_error(path, e))?;
    let size = f.metadata().map_err(|e| io_error(path, e))?.len();
    if offset + bytes.len() as u64 > size {
        return Err(format!("{}: too short for this bank", path.display()));
    }
    f.seek(SeekFrom::Start(offset)).map_err(|e| io_error(path, e))?;
    f.write_all(bytes).map_err(|e| io_error(path, e))?;
    f.sync_all().map_err(|e| io_error(path, e))
}

/// The bank's 16 MB program image, big-endian bytes, of "Standard" or "Custom".
pub fn pack_program_read(pack: &str, bank: usize, kind: &str) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    for simm in 1..=2 {
        let (u9, u10, per) = program_pair(pack, simm, kind)?;
        let (offset, len) = (bank as u64 * per * 2, (per * 2) as usize);
        let a = read_at(&u9, offset, len)?;
        let b = read_at(&u10, offset, len)?;
        out.reserve(2 * len);
        for (h9, h10) in a.as_chunks::<2>().0.iter().zip(b.as_chunks::<2>().0) {
            out.extend_from_slice(&[h9[1], h9[0], h10[1], h10[0]]);
        }
    }
    Ok(out)
}

/// Write a 16 MB program image (big-endian bytes) into the bank of the "Standard" or the "Custom" files.
pub fn pack_program_write(pack: &str, bank: usize, kind: &str, image: &[u8]) -> Result<(), String> {
    for simm in 1..=2usize {
        let (u9, u10, per) = program_pair(pack, simm, kind)?;
        let part = &image[((simm - 1) * SIMM).min(image.len())..(simm * SIMM).min(image.len())];
        if part.len() as u64 != per * 4 {
            return Err("the program image does not fill a bank".to_string());
        }
        let mut a = Vec::with_capacity(part.len() / 2);
        let mut b = Vec::with_capacity(part.len() / 2);
        for w in part.as_chunks::<4>().0 {
            a.extend_from_slice(&[w[1], w[0]]);
            b.extend_from_slice(&[w[3], w[2]]);
        }
        let offset = bank as u64 * per * 2;
        write_at(&u9, offset, &a)?;
        write_at(&u10, offset, &b)?;
    }
    Ok(())
}

/// The graphics file of SIMM n (3 to 6): `SIMM 3-6/SIMM<n>_Final*.bin`.
fn gfx_file(pack: &str, n: u8, variant: Option<&str>) -> Result<PathBuf, String> {
    let d = Path::new(pack).join("SIMM 3-6");
    let stem = format!("SIMM{n}_Final");
    let mut fs = bin_files(&d, &stem);
    if fs.len() > 1 {
        // 2021-04-02: SIMM5_Final_MakotoFIX.bin and ..._reTHIRD.bin
        let Some(v) = variant else {
            return Err(format!(
                "{} has several files for SIMM {n} ({}): say which with --gfx-variant (the text between \"Final\" and \
                 \".bin\", for example _MakotoFIX)",
                d.display(),
                fs.join(", ")
            ));
        };
        fs.retain(|f| suffix(f, &stem) == v);
    }
    if fs.len() != 1 {
        return Err(format!("{}: no file {stem}{}.bin", d.display(), variant.unwrap_or("")));
    }
    Ok(d.join(&fs[0]))
}

/// Where byte j of chip i lies in the 16 MB block of its bank.
#[inline]
fn chip_byte(i: u8, j: usize) -> usize {
    let lane_start = 1 - (i as usize % 2);
    let o = (3 - i as usize / 2) * CHIP;
    lane_start + 2 * (o + j)
}

/// The bank's graphics chips, SIMM 3 to 6, chips 0 to 7 of each.
pub fn pack_gfx_read(pack: &str, bank: usize, variant: Option<&str>) -> Result<Chips, String> {
    let mut out: Chips = Vec::new();
    for n in 3..=6u8 {
        let path = gfx_file(pack, n, variant)?;
        let size = std::fs::metadata(&path).map_err(|e| io_error(&path, e))?.len();
        let lo = (bank as u64 * GFX_BANK).min(size);
        let hi = ((bank as u64 + 1) * GFX_BANK).min(size);
        let blk = read_at(&path, lo, (hi - lo) as usize)?;
        for i in 0..8u8 {
            let chip: Vec<u8> = (0..CHIP).map_while(|j| blk.get(chip_byte(i, j)).copied()).collect();
            out.push(((n, i), chip));
        }
    }
    Ok(out)
}

/// Write the chips given into the bank; the chips of the bank that are not given stay as they are.
pub fn pack_gfx_write(pack: &str, bank: usize, variant: Option<&str>, chips: &Chips) -> Result<(), String> {
    for n in 3..=6u8 {
        let path = gfx_file(pack, n, variant)?;
        let mine: Vec<&(ChipId, Vec<u8>)> = chips.iter().filter(|((simm, _), _)| *simm == n).collect();
        if mine.is_empty() {
            continue;
        }
        let size = std::fs::metadata(&path).map_err(|e| io_error(&path, e))?.len();
        let offset = bank as u64 * GFX_BANK;
        if size < offset + GFX_BANK {
            return Err(format!("{}: too short for bank {bank}: not a Darksoft graphics file", path.display()));
        }
        let mut blk = read_at(&path, offset, GFX_BANK as usize)?;
        for ((_, i), data) in mine {
            if data.len() != CHIP || *i > 7 {
                return Err(format!("simm{n}.{i}: a graphics chip is 2 MB"));
            }
            for (j, &b) in data.iter().enumerate() {
                blk[chip_byte(*i, j)] = b;
            }
        }
        write_at(&path, offset, &blk)?;
    }
    Ok(())
}

/// The graphics chip a name is for: it ends in `-simm<3-6>.<0-7>`.
fn gfx_chip(name: &str) -> Option<ChipId> {
    let b = name.as_bytes();
    if b.len() < 8 {
        return None;
    }
    let t = &b[b.len() - 8..];
    if &t[..5] == b"-simm" && matches!(t[5], b'3'..=b'6') && t[6] == b'.' && matches!(t[7], b'0'..=b'7') {
        Some((t[5] - b'0', t[7] - b'0'))
    } else {
        None
    }
}

/// The graphics chips of a MAME set (.zip or folder).
pub fn read_gfx_chips(path: &str) -> Result<Chips, String> {
    let mut files = SetFiles::open(path).ok_or_else(|| format!("{path}: not a folder and not a .zip"))?;
    let mut out: Chips = Vec::new();
    for n in files.names() {
        if let Some(chip) = gfx_chip(&n) {
            let d = files.get(&n)?;
            if d.len() != CHIP {
                return Err(format!("{n}: a graphics chip is 2 MB"));
            }
            match out.iter_mut().find(|(c, _)| *c == chip) {
                Some(slot) => slot.1 = d,
                None => out.push((chip, d)),
            }
        }
    }
    Ok(out)
}

fn write_new(path: &Path, bytes: &[u8]) -> Result<(), String> {
    std::fs::write(path, bytes).map_err(|e| io_error(path, e))
}

fn bank_of(bank: i64) -> Result<usize, String> {
    if (0..NBANK as i64).contains(&bank) { Ok(bank as usize) } else { Err("--bank is 0 to 7".to_string()) }
}

pub(crate) fn is_zip(path: &Path) -> bool {
    File::open(path).ok().and_then(|f| zip::ZipArchive::new(f).ok()).is_some()
}

#[derive(Default, Clone)]
pub struct FromDarksoftArgs {
    /// The folder that holds "SIMM 1-2" and "SIMM 3-6".
    pub pack: String,
    pub bank: i64,
    /// Make MAME chips for this game's machine and key; None: only the two program images.
    pub game: Option<String>,
    /// Which graphics file when the pack has several for a SIMM (the text between "Final" and ".bin").
    pub gfx_variant: Option<String>,
    pub out: String,
}

/// One bank of a Darksoft pack as raw program images and, with a game, as a MAME set. Reads the pack only.
pub fn cmd_from_darksoft(a: &FromDarksoftArgs, log: Log) -> Result<(), String> {
    let bank = bank_of(a.bank)?;
    let std_img = pack_program_read(&a.pack, bank, "Standard")?;
    let cus_img = pack_program_read(&a.pack, bank, "Custom")?;
    let out = Path::new(&a.out);
    std::fs::create_dir_all(out).map_err(|e| io_error(out, e))?;
    write_new(&out.join(format!("bank{bank}-standard.bin")), &std_img)?;
    write_new(&out.join(format!("bank{bank}-custom.bin")), &cus_img)?;
    log(&format!(
        "bank {bank}: written {}/bank{bank}-standard.bin and bank{bank}-custom.bin (16 MB program images)",
        a.out
    ));
    let Some(name) = a.game.as_deref().filter(|g| !g.is_empty()) else {
        log("no --game: no MAME set made");
        return Ok(());
    };
    let g = game(name).ok_or_else(|| {
        format!("{name}: not a game this knows ({})", GAMES.iter().map(|g| g.name).collect::<Vec<_>>().join(", "))
    })?;
    let d = out.join(name);
    std::fs::create_dir_all(&d).map_err(|e| io_error(&d, e))?;
    let (prog, note) = match g.key {
        // 2nd Impact's machine runs the key-0 form as it is
        None => (cus_img, "the Custom SH2 program as it is (key 0)".to_string()),
        Some((k1, k2)) => {
            let m = mask_table(BASE, std_img.len(), k1, k2);
            let x: Vec<u16> = be16(&std_img).iter().zip(&m).map(|(a, b)| a ^ b).collect();
            (bytes_of(&x), format!("the Standard SH2 program XORed whole with the key {k1:08X} {k2:08X}"))
        }
    };
    let rows = prog.len() / 4;
    for simm in 1..=2usize {
        let (lo, hi) = (((simm - 1) * CHIP).min(rows), (simm * CHIP).min(rows));
        for k in 0..4usize {
            let chip: Vec<u8> = (lo..hi).map(|r| prog[4 * r + k]).collect();
            write_new(&d.join(format!("{name}-simm{simm}.{k}")), &chip)?;
        }
    }
    let gfx = pack_gfx_read(&a.pack, bank, a.gfx_variant.as_deref())?;
    for ((n, i), data) in &gfx {
        write_new(&d.join(format!("{name}-simm{n}.{i}")), data)?;
    }
    log(&format!(
        "{}: MAME chips for {}: {name}-simm1.0 .. simm2.3 ({note}) and {} graphics chips {name}-simm3.0 .. simm6.7",
        d.display(),
        g.title,
        gfx.len()
    ));
    log("add the BIOS chip of the MAME set you want to run it as (a NO CD one), and name the folder after that set. \
         MAME takes the chips it knows by name and reports wrong checksums where the bank differs from the official set.");
    Ok(())
}

#[derive(Default, Clone)]
pub struct CopyBankArgs {
    /// The pack to take the bank from (your untouched original, say). Only read.
    pub source: String,
    /// The pack to write into: a COPY.
    pub pack: String,
    /// The bank to take: "0" to "7", or "all" for all eight banks, each to its own number.
    pub bank: String,
    /// The bank to write (None: the same number).
    pub to_bank: Option<i64>,
    /// Copy the two program files only.
    pub no_gfx: bool,
    /// Which graphics file of the source when it has several for a SIMM.
    pub gfx_variant: Option<String>,
    /// Which graphics file of `pack` when it has several (None: as the source).
    pub to_gfx_variant: Option<String>,
    /// Really write into `pack` (without it: a dry run).
    pub write: bool,
}

/// The path with its links followed, as far as it exists (what Python's os.path.realpath gives for the cases
/// that matter here: two names of one folder).
pub(crate) fn real_path(p: &str) -> PathBuf {
    std::fs::canonicalize(p).unwrap_or_else(|_| {
        let path = Path::new(p);
        let joined = if path.is_absolute() {
            path.to_path_buf()
        } else {
            std::env::current_dir().unwrap_or_default().join(path)
        };
        let mut out = PathBuf::new();
        for c in joined.components() {
            match c {
                std::path::Component::CurDir => {}
                std::path::Component::ParentDir => {
                    out.pop();
                }
                other => out.push(other.as_os_str()),
            }
        }
        out
    })
}

fn differing(a: &[u8], b: &[u8]) -> usize {
    a.iter().zip(b).filter(|(x, y)| x != y).count() + a.len().abs_diff(b.len())
}

/// One bank of a pack, or all eight, copied into another pack as it is: both program files and the graphics.
/// Without `write` nothing is written. With it the files of `pack` are changed in place; the source is only read.
pub fn cmd_copy_bank(a: &CopyBankArgs, log: Log) -> Result<(), String> {
    let banks: Vec<usize> = if a.bank == "all" {
        if a.to_bank.is_some() {
            return Err("--bank all copies every bank to its own number: leave --to-bank out".to_string());
        }
        (0..NBANK).collect()
    } else {
        let digits = !a.bank.is_empty() && a.bank.bytes().all(|b| b.is_ascii_digit());
        match a.bank.parse::<usize>() {
            Ok(n) if digits && n < NBANK => vec![n],
            _ => return Err("--bank is 0 to 7, or all".to_string()),
        }
    };
    if a.to_bank.is_some_and(|to| !(0..NBANK as i64).contains(&to)) {
        return Err("--bank and --to-bank are 0 to 7".to_string());
    }
    let tv = a.to_gfx_variant.as_deref().or(a.gfx_variant.as_deref());
    for bank in banks {
        let to = a.to_bank.map(|t| t as usize).unwrap_or(bank);
        if real_path(&a.source) == real_path(&a.pack) && to == bank {
            return Err("the source pack and --pack are the same folder and the same bank: nothing to copy".to_string());
        }
        log(&format!("bank {bank} of {} -> bank {to} of {}", a.source, a.pack));
        let mut parts: Vec<(&str, Vec<u8>)> = Vec::new();
        for kind in ["Standard", "Custom"] {
            let src = pack_program_read(&a.source, bank, kind)?;
            let now = pack_program_read(&a.pack, to, kind)?;
            let diff = differing(&src, &now);
            log(&format!(
                "  {kind} SH2 program: {diff} bytes differ{}",
                if diff == 0 { " (the bank holds it already)" } else { "" }
            ));
            parts.push((kind, src));
        }
        let mut gfx: Chips = Vec::new();
        if !a.no_gfx {
            gfx = pack_gfx_read(&a.source, bank, a.gfx_variant.as_deref())?;
            let now = pack_gfx_read(&a.pack, to, tv)?;
            let diff: usize = gfx
                .iter()
                .map(|(chip, d)| {
                    differing(d, now.iter().find(|(c, _)| c == chip).map(|(_, x)| x.as_slice()).unwrap_or(&[]))
                })
                .sum();
            log(&format!(
                "  graphics, SIMM 3 to 6: {diff} bytes differ{}",
                if diff == 0 { " (the bank holds them already)" } else { "" }
            ));
        } else {
            log("  graphics: left as they are (--no-gfx)");
        }
        if !a.write {
            log(&format!(
                "nothing written (no --write). With --write, bank {to} of {} becomes a copy of that bank.",
                a.pack
            ));
            continue;
        }
        for (kind, src) in &parts {
            pack_program_write(&a.pack, to, kind, src)?;
        }
        if !gfx.is_empty() {
            pack_gfx_write(&a.pack, to, tv, &gfx)?;
        }
        log(&format!(
            "bank {to} of {} written: Standard SH2 and Custom SH2 program files{}",
            a.pack,
            if gfx.is_empty() { "" } else { ", graphics" }
        ));
    }
    Ok(())
}

#[derive(Clone)]
pub struct ToDarksoftArgs {
    /// A MAME set (.zip or folder) or a plain program image. With `image` given, only the name it goes by.
    pub source: String,
    /// The program itself, as a plain (Standard SH2) image, instead of a file: `slots` hands over a bank of a
    /// pack this way.
    pub image: Option<Vec<u8>>,
    /// `image` is the Custom SH2 program of a 2nd Impact bank (key 0), to be read as the cartridge reads it:
    /// `slots` corrects Darksoft's Standard file of that game this way.
    pub key0: bool,
    /// The folder that holds "SIMM 1-2" and "SIMM 3-6": a COPY.
    pub pack: String,
    pub bank: i64,
    pub game: Option<String>,
    pub rev: Option<String>,
    /// Make Darksoft's changes for his BIOS (region from his menu, cart ID, Red Earth's CD check): Some(true), the
    /// default; Some(false) says they are not made; None takes the program as it is and says nothing about them
    /// (a bank of a pack, in `slots`).
    pub ultrabios: Option<bool>,
    /// Bring every SIMM's byte sum to the value the test menu's SIMM check expects. On by default.
    pub sums: bool,
    /// The sum byte of SIMM 1 (--simm1): false ("table") brings its sum to the value the SIMM check expects; true
    /// ("darksoft") puts in his own byte when the program is one of his, and leaves the byte alone otherwise.
    pub simm1_darksoft: bool,
    /// Apply this project's widescreen patch first, when one fits the program.
    pub widescreen: bool,
    /// Put in Darksoft's fix of the Ken vs Makoto reset (3rd Strike 990512 only).
    pub makoto_fix: bool,
    /// A folder with the patch files; None: the ones built in.
    pub patches: Option<String>,
    /// A set to take the graphics chips from (default: the source set).
    pub gfx: Option<String>,
    /// Leave the bank's graphics as they are.
    pub no_gfx: bool,
    pub gfx_variant: Option<String>,
    /// Really write into the pack (without it: a dry run).
    pub write: bool,
    pub entry: Vec<String>,
    pub code: Vec<String>,
    pub data: Vec<String>,
}

impl Default for ToDarksoftArgs {
    fn default() -> Self {
        ToDarksoftArgs {
            source: String::new(),
            image: None,
            key0: false,
            pack: String::new(),
            bank: 0,
            game: None,
            rev: None,
            ultrabios: Some(true),
            sums: true,
            simm1_darksoft: false,
            widescreen: false,
            makoto_fix: false,
            patches: None,
            gfx: None,
            no_gfx: false,
            gfx_variant: None,
            write: false,
            entry: Vec::new(),
            code: Vec::new(),
            data: Vec::new(),
        }
    }
}

fn byte_sum(bytes: &[u8]) -> u8 {
    bytes.iter().fold(0u8, |s, &b| s.wrapping_add(b))
}

/// A MAME set or a plain program image into one bank of a Darksoft pack: Standard, Custom and graphics.
/// Without `write` nothing is written. With it the pack's files are changed in place.
pub fn cmd_to_darksoft(a: &ToDarksoftArgs, log: Log) -> Result<(), String> {
    let bank = bank_of(a.bank)?;
    let mut gfx: Chips = Vec::new();
    let source = Path::new(&a.source);
    let given_game = a.game.clone().filter(|g| !g.is_empty());
    let (stored, key, name): (Vec<u8>, Key, Option<String>) = if a.image.is_some()
        || (source.is_file() && !is_zip(source))
    {
        let stored = match &a.image {
            Some(image) => image.clone(),
            None => read_file(&a.source)?,
        };
        if stored.len() != SIMM && stored.len() != 2 * SIMM {
            return Err(format!(
                "{}: a plain program image is 8 or 16 MB; or give a MAME set (.zip or folder)",
                a.source
            ));
        }
        if a.key0 {
            log(&format!("{}: its Custom SH2 program, read as the cartridge reads it", a.source));
            (stored, Key::Zero, Some("sfiii2".to_string()))
        } else {
            log(&format!("{}: taken as a plain (Standard SH2) program", a.source));
            (stored, Key::Plain, given_game)
        }
    } else if crate::unicd::is_unicd(source) {
        let (stored, chips, found) = crate::unicd::read_unicd(&a.source)?;
        let name = given_game.or(found.map(str::to_string));
        let of = name.as_deref().and_then(game).map(|g| format!(" of {}", g.title)).unwrap_or_default();
        log(&format!(
            "{}: a game folder of a UniCD image, a plain (Standard SH2) program{of}; {} graphics chips",
            a.source,
            chips.len()
        ));
        gfx = chips;
        (stored, Key::Plain, name)
    } else {
        let (pre, stored) = read_set(&a.source, a.rev.as_deref(), log)?;
        let name = given_game.unwrap_or_else(|| pre.clone());
        let Some(g) = game(&name) else {
            let all: Vec<&str> = GAMES.iter().map(|g| g.name).collect();
            return Err(format!(
                "chips named \"{pre}\": not a game this knows; say which with --game ({})",
                all.join(", ")
            ));
        };
        log(&format!("{}: {}", g.title, if g.key.is_none() { "stored for key 0" } else { "stored with the game key" }));
        gfx = read_gfx_chips(&a.source)?;
        let key = match g.key {
            None => Key::Zero,
            Some((k1, k2)) => Key::Game(k1, k2),
        };
        (stored, key, Some(name))
    };
    // a set is looked up by its checksum; a plain image is not
    let official = key != Key::Plain && !a.key0;
    let (stored, patch) =
        identify(name.as_deref(), stored, key, a.ultrabios, a.patches.as_deref(), official, a.makoto_fix, log)?;
    let (stored, key, marks) = widescreen(stored, key, patch, a.widescreen, log)?;
    if let Some(path) = a.gfx.as_deref().filter(|p| !p.is_empty()) {
        gfx = read_gfx_chips(path)?;
    }
    let hints = parse_hints(&a.entry, &a.code, &a.data)?;
    let an = analyze_image(
        &stored,
        key,
        &mut |line: &str| log(&format!("  {line}")),
        &hints,
        marks.as_ref().map(|p| p.runs.as_slice()),
    )?;
    let p16 = be16(&an.plain);
    let m0 = mask_table(BASE, an.plain.len(), 0, 0);
    // an official key-0 image has its padding XORed too: keep it
    let stored_inst: Vec<bool> = (0..p16.len()).map(|i| an.inst[i] || (an.pad_xored && an.pad[i])).collect();
    let custom: Vec<u16> = (0..p16.len()).map(|i| if stored_inst[i] { p16[i] ^ m0[i] } else { p16[i] }).collect();
    // a game with one program SIMM: SIMM 2 stays empty
    let fill = vec![0xFFu8; (2 * SIMM).saturating_sub(an.plain.len())];
    log(&format!(
        "program: {} SIMM, {} instruction halfwords; graphics chips: {}",
        an.plain.len() / SIMM,
        an.inst.iter().filter(|&&x| x).count(),
        gfx.len()
    ));
    let mut std_img = [an.plain.as_slice(), &fill].concat();
    let mut cus_img = [bytes_of(&custom).as_slice(), &fill].concat();
    if a.sums {
        log("byte sums for the SIMM check (the table in the BIOS: SIMM 1-6 = 3F E9 DF 8E E1 50):");
        let simm1 = a.simm1_darksoft;
        fix_program_sums(&mut std_img, None, &mut |line: &str| log(&format!("  {line}")), "Standard ", simm1);
        fix_program_sums(
            &mut cus_img,
            Some(&stored_inst),
            &mut |line: &str| log(&format!("  {line}")),
            "Custom   ",
            simm1,
        );
    } else {
        log("byte sums: not adjusted (--no-sums); the SIMM check of the test menu will show the changed SIMMs as NG");
    }
    for kind in ["Standard", "Custom"] {
        for simm in 1..=2 {
            for u in ["U9", "U10"] {
                // all there?
                pack_file(&a.pack, &format!("SIMM 1-2/{kind} SH2"), &format!("SIMM{simm}_Jumper_{u}_{kind}SH2"), None)?;
            }
        }
    }
    let do_gfx = !gfx.is_empty() && !a.no_gfx;
    if do_gfx && a.sums {
        // the graphics SIMMs as they will be in the bank: the chips written, the others as the bank has them
        let now = pack_gfx_read(&a.pack, bank, a.gfx_variant.as_deref())?;
        for n in 3..=6u8 {
            let mine: Vec<u8> = (0..8u8).filter(|&i| gfx.iter().any(|(c, _)| *c == (n, i))).collect();
            let mut total = 0u8;
            for i in 0..8u8 {
                let chip = gfx.iter().chain(now.iter()).find(|(c, _)| *c == (n, i)).map(|(_, d)| d.as_slice());
                total = total.wrapping_add(byte_sum(chip.unwrap_or(&[])));
            }
            let want = simm_sum(n);
            let Some(&last) = mine.last() else {
                log(&format!(
                    "  graphics SIMM {n}: no chip of this game, left as the bank has it (byte sum {total:02X}, table {want:02X})"
                ));
                continue;
            };
            if let Some((_, chip)) = gfx.iter_mut().find(|(c, _)| *c == (n, last))
                && let Some(b) = chip.get_mut(GFX_SUM_BYTE)
            {
                *b = b.wrapping_add(want).wrapping_sub(total);
                log(&format!(
                    "  graphics SIMM {n}: byte sum {total:02X} -> {want:02X} (byte {GFX_SUM_BYTE:06X} of chip simm{n}.{last} = {:02X})",
                    *b
                ));
            }
        }
    }
    if !a.write {
        log(&format!(
            "nothing written (no --write). With --write, bank {bank} of {} would get the Standard SH2 program, the \
             Custom SH2 program and the graphics chips. Work on a COPY of your pack.",
            a.pack
        ));
        return Ok(());
    }
    pack_program_write(&a.pack, bank, "Standard", &std_img)?;
    pack_program_write(&a.pack, bank, "Custom", &cus_img)?;
    if do_gfx {
        pack_gfx_write(&a.pack, bank, a.gfx_variant.as_deref(), &gfx)?;
    }
    log(&format!(
        "bank {bank} of {} written: Standard SH2 and Custom SH2 program files{}",
        a.pack,
        if do_gfx { format!(", {} graphics chips", gfx.len()) } else { ", graphics left as they were".to_string() }
    ));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn graphics_chip_names() {
        assert_eq!(gfx_chip("jojo-simm3.0"), Some((3, 0)));
        assert_eq!(gfx_chip("sfiii3(__990608)-simm6.7"), Some((6, 7)));
        assert_eq!(gfx_chip("jojo-simm2.0"), None);
        assert_eq!(gfx_chip("jojo-simm7.0"), None);
        assert_eq!(gfx_chip("jojo-simm3.8"), None);
        assert_eq!(gfx_chip("simm3.0"), None);
    }

    /// Chip i of a bank is every other byte of it: the odd bytes for even i, the even bytes for odd i, starting
    /// (3 - i / 2) * 2 MB into that lane. The eight chips together cover the 16 MB block exactly once.
    #[test]
    fn chip_layout_covers_the_bank_once() {
        assert_eq!(chip_byte(0, 0), 1 + 2 * 3 * CHIP);
        assert_eq!(chip_byte(1, 0), 2 * 3 * CHIP);
        assert_eq!(chip_byte(6, 0), 1);
        assert_eq!(chip_byte(7, 0), 0);
        assert_eq!(chip_byte(7, CHIP - 1), 2 * CHIP - 2);
        let mut seen = vec![0u8; GFX_BANK as usize];
        for i in 0..8u8 {
            for j in [0, 1, CHIP / 2, CHIP - 1] {
                seen[chip_byte(i, j)] += 1;
            }
            assert!(chip_byte(i, CHIP - 1) < GFX_BANK as usize);
        }
        assert!(seen.iter().all(|&x| x <= 1));
        let mut starts: Vec<usize> = (0..8u8).map(|i| chip_byte(i, 0)).collect();
        starts.sort_unstable();
        assert_eq!(starts, vec![0, 1, 2 * CHIP, 2 * CHIP + 1, 4 * CHIP, 4 * CHIP + 1, 6 * CHIP, 6 * CHIP + 1]);
    }

    #[test]
    fn bank_numbers() {
        assert_eq!(bank_of(0), Ok(0));
        assert_eq!(bank_of(7), Ok(7));
        assert_eq!(bank_of(8), Err("--bank is 0 to 7".to_string()));
        assert_eq!(bank_of(-1), Err("--bank is 0 to 7".to_string()));
    }

    /// A pack made of small stand-in files (no game data): writing one bank of the program files and reading it
    /// back gives the image, and every other bank keeps its bytes.
    #[test]
    fn program_bank_round_trip_touches_one_bank_only() {
        // under target/, not the system's temporary folder (128 MB of stand-in files)
        let root =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("target").join(format!("pack-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let dir = root.join("SIMM 1-2").join("Standard SH2");
        std::fs::create_dir_all(&dir).unwrap();
        // 32 MB files, as in a real pack: a bank holds 2 M halfwords of each
        let filler: Vec<u8> = (0..32usize << 20).map(|k| (k * 7 + k / 255) as u8).collect();
        let names = ["SIMM1_Jumper_U9", "SIMM1_Jumper_U10", "SIMM2_Jumper_U9", "SIMM2_Jumper_U10"];
        for n in names {
            std::fs::write(dir.join(format!("{n}_StandardSH2.bin")), &filler).unwrap();
        }
        let pack = root.to_string_lossy().into_owned();
        let image: Vec<u8> = (0..16usize << 20).map(|k| (k * 13 + k / 251) as u8).collect();
        pack_program_write(&pack, 3, "Standard", &image).unwrap();
        assert!(pack_program_read(&pack, 3, "Standard").unwrap() == image);
        let bank = 4usize << 20;
        for n in names {
            let now = std::fs::read(dir.join(format!("{n}_StandardSH2.bin"))).unwrap();
            assert_eq!(now.len(), filler.len());
            for b in 0..8 {
                let same = now[b * bank..(b + 1) * bank] == filler[b * bank..(b + 1) * bank];
                assert_eq!(same, b != 3, "{n} bank {b}");
            }
        }
        // an image that is not 16 MB is refused before anything is written
        assert!(pack_program_write(&pack, 2, "Standard", &image[..1000]).is_err());
        assert!(pack_program_read(&pack, 3, "Custom").is_err()); // no Custom folder
        let _ = std::fs::remove_dir_all(&root);
    }
}
