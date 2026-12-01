//! Recognizing a program, and this project's widescreen patches (port of that block of tools/cps3table.py and of
//! its `identify` command).
//!
//! The ten patch files are built into the program (patches/ of this project, copies of the files of the CPS-3
//! widescreen project); `--patches DIR` reads them from a folder instead.

use crate::crypt::mask_table;
use crate::kit::{Change, MAKOTO_FIX, Makoto, makoto_state, show_changes};
use crate::sh2map::BASE;
use crate::table::{GAMES, Key, Log, be16, bytes_of, game, read_file, read_set, sha256_hex};
use std::path::Path;

/// SHA-256 of the program as the official set stores it (the SIMM 1 and 2 chips interleaved).
const OFFICIAL: [(&str, &str); 7] = [
    ("8ad7d630d0eb93c0d8541ca0f2699389415606fc69f79552a0f0f8cdee3e47ef", "Street Fighter III 3rd Strike 990512"),
    ("b34dc7bf6bcaf5e05e7f4254fcfa10d6e870c18f60adb16d91d3c9eae9c93fec", "Street Fighter III 3rd Strike 990608"),
    ("dcb6a22d7c9f0b1d7eedf404781206478570dcc8ae30d09e64ae1eb6380b3e12", "Red Earth / Warzard 961121"),
    ("7e5bea9b42534bdfdfabc9fefb8037c07323d82351efa83f8de978327586ee8f", "JoJo's Venture 990128"),
    ("14551eb0853bc92db2888a649770308083cc071241bb135aa7316f96283aac46", "JoJo's Bizarre Adventure (HFTF) 990927"),
    ("f4388814c3c979cbcd0faafd540556062e805b42f60f70b77f7f04c78626a756", "JoJo's Bizarre Adventure (HFTF) 991015"),
    ("127ea590b588006b79cc787fb9cc1a4af9d6944bf2720fc518570a3001d52a87", "Street Fighter III 2nd Impact 970930"),
];

/// The official program a stored image is, by its checksum.
pub(crate) fn official_name(stored: &[u8]) -> Option<&'static str> {
    let hash = sha256_hex(stored);
    OFFICIAL.iter().find(|(h, _)| *h == hash).map(|(_, name)| *name)
}

/// (patch file, the program it was made for, the file as built in), tried in this order: the first that fits is
/// the one. 4rd Strike is a hack of 3rd Strike 990608 that uses the room Makoto Fix's patch puts its code in, so
/// its patch comes after.
const WIDESCREEN: [(&str, &str, &str); 10] = [
    (
        "bank0-sfiii-new-generation",
        "Street Fighter III New Generation 970204",
        include_str!("../patches/bank0-sfiii-new-generation.json"),
    ),
    ("bank1-warzard", "Red Earth / Warzard 961121", include_str!("../patches/bank1-warzard.json")),
    ("bank3-jojos-venture", "JoJo's Venture 981202", include_str!("../patches/bank3-jojos-venture.json")),
    ("jojos-venture-990128", "JoJo's Venture 990128", include_str!("../patches/jojos-venture-990128.json")),
    (
        "bank4-jojos-bizarre-adventure",
        "JoJo's Bizarre Adventure (HFTF) 990913",
        include_str!("../patches/bank4-jojos-bizarre-adventure.json"),
    ),
    (
        "jojos-bizarre-adventure-990927",
        "JoJo's Bizarre Adventure (HFTF) 990927",
        include_str!("../patches/jojos-bizarre-adventure-990927.json"),
    ),
    (
        "jojos-bizarre-adventure-991015",
        "JoJo's Bizarre Adventure (HFTF) 991015",
        include_str!("../patches/jojos-bizarre-adventure-991015.json"),
    ),
    (
        "bank5-sfiii-3rd-strike",
        "Street Fighter III 3rd Strike 990512",
        include_str!("../patches/bank5-sfiii-3rd-strike.json"),
    ),
    (
        "bank6-sfiii-makoto-fix",
        "Street Fighter III 3rd Strike 990608",
        include_str!("../patches/bank6-sfiii-makoto-fix.json"),
    ),
    ("bank7-sfiii-4rd-strike", "Street Fighter III 4rd Strike", include_str!("../patches/bank7-sfiii-4rd-strike.json")),
];

/// Bytes of one program SIMM.
pub const SIMM: usize = 0x80_0000;

/// One place a patch changes.
pub struct Run {
    /// Offset in the program (from 06000000).
    pub off: usize,
    /// The bytes the patch was made against.
    pub old: Vec<u8>,
    /// The bytes it puts there.
    pub new: Vec<u8>,
    /// Which of the new bytes are instructions: (offset in the run, bytes).
    pub code: Vec<(usize, usize)>,
}

pub struct Patch {
    pub name: &'static str,
    /// The program it was made for.
    pub label: &'static str,
    pub runs: Vec<Run>,
}

impl Patch {
    /// The bytes the patch writes.
    fn size(&self) -> usize {
        self.runs.iter().map(|r| r.new.len()).sum()
    }
}

fn parse_hex(text: &str) -> Option<u64> {
    let t = text.trim();
    let t = t.strip_prefix("0x").or_else(|| t.strip_prefix("0X")).unwrap_or(t);
    u64::from_str_radix(t, 16).ok()
}

/// Bytes from hex digits; white space between them is allowed.
fn from_hex(text: &str) -> Option<Vec<u8>> {
    let digits: Vec<u8> = text.bytes().filter(|b| !b.is_ascii_whitespace()).collect();
    if !digits.len().is_multiple_of(2) {
        return None;
    }
    digits.as_chunks::<2>().0.iter().map(|d| u8::from_str_radix(std::str::from_utf8(d).ok()?, 16).ok()).collect()
}

/// The runs of a patch file: keys `base` and `runs` (each `addr`, `old`, `new`, `code`).
fn parse_patch(text: &str, what: &str) -> Result<Vec<Run>, String> {
    let bad = || format!("{what}: not a patch file of this project");
    let doc: serde_json::Value = serde_json::from_str(text).map_err(|e| format!("{what}: {e}"))?;
    let base = doc.get("base").and_then(|v| v.as_str()).and_then(parse_hex).ok_or_else(bad)?;
    let mut runs = Vec::new();
    for r in doc.get("runs").and_then(|v| v.as_array()).ok_or_else(bad)? {
        let addr = r.get("addr").and_then(|v| v.as_str()).and_then(parse_hex).ok_or_else(bad)?;
        let old = r.get("old").and_then(|v| v.as_str()).and_then(from_hex).ok_or_else(bad)?;
        let new = r.get("new").and_then(|v| v.as_str()).and_then(from_hex).ok_or_else(bad)?;
        let mut code = Vec::new();
        for c in r.get("code").and_then(|v| v.as_array()).ok_or_else(bad)? {
            let o = c.get(0).and_then(|v| v.as_u64()).ok_or_else(bad)?;
            let n = c.get(1).and_then(|v| v.as_u64()).ok_or_else(bad)?;
            code.push((o as usize, n as usize));
        }
        runs.push(Run { off: addr.checked_sub(base).ok_or_else(bad)? as usize, old, new, code });
    }
    Ok(runs)
}

/// The patches: the ones built in (folder None), or the ones of them a folder holds as `<name>.json`.
pub fn load_patches(folder: Option<&str>) -> Result<Vec<Patch>, String> {
    let mut out = Vec::new();
    for (name, label, built_in) in WIDESCREEN {
        let runs = match folder {
            None => parse_patch(built_in, name)?,
            Some(dir) => {
                let path = Path::new(dir).join(format!("{name}.json"));
                if !path.is_file() {
                    continue;
                }
                let shown = path.display().to_string();
                let text = std::fs::read_to_string(&path).map_err(|e| format!("{shown}: {e}"))?;
                parse_patch(&text, &shown)?
            }
        };
        out.push(Patch { name, label, runs });
    }
    Ok(out)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum State {
    Fits,
    Applied,
    No,
}

/// (the state, how many of the runs fit). A run fits where the image holds the bytes the patch was made against,
/// or where it lies in a SIMM 2 that the image does not have or that is empty (FF) there.
pub fn patch_state(image: &[u8], runs: &[Run]) -> (State, usize) {
    let (mut fit, mut done) = (0, 0);
    for r in runs {
        let lo = r.off.min(image.len());
        let have = &image[lo..(r.off + r.old.len()).min(image.len())];
        let empty = have.len() == r.old.len() && have.iter().all(|&b| b == 0xFF);
        if have == r.old.as_slice() || (r.off >= SIMM && (r.off >= image.len() || empty)) {
            fit += 1;
        } else if have == r.new.as_slice() {
            done += 1;
        }
    }
    if fit == runs.len() {
        return (State::Fits, fit);
    }
    (if done == runs.len() { State::Applied } else { State::No }, fit)
}

/// (the patch that fits `image` or None, the lines that say what was found).
pub fn find_patch(image: &[u8], folder: Option<&str>) -> Result<(Option<Patch>, Vec<String>), String> {
    if let Some(dir) = folder
        && !Path::new(dir).is_dir()
    {
        return Ok((
            None,
            vec![format!("widescreen patch: no patch files here ({dir}); --patches DIR says where they are")],
        ));
    }
    let patches = load_patches(folder)?;
    let labels: Vec<&str> = patches.iter().map(|p| p.label).collect();
    let mut best: Option<(&str, usize, usize)> = None;
    for p in patches {
        let (state, fit) = patch_state(image, &p.runs);
        match state {
            State::Fits => {
                let line = format!(
                    "widescreen patch: {} fits this program (made for {}: {} places, {} bytes)",
                    p.name,
                    p.label,
                    p.runs.len(),
                    p.size()
                );
                return Ok((Some(p), vec![line]));
            }
            State::Applied => {
                return Ok((
                    None,
                    vec![format!("widescreen patch: {} is already in this program (made for {})", p.name, p.label)],
                ));
            }
            State::No => {}
        }
        if best.is_none_or(|(_, best_fit, best_runs)| fit * best_runs > best_fit * p.runs.len()) {
            best = Some((p.name, fit, p.runs.len()));
        }
    }
    let mut line = "widescreen patch: none fits this program".to_string();
    if let Some((name, fit, runs)) = best
        && fit != 0
    {
        line.push_str(&format!(" (the nearest, {name}, fits at {fit} of its {runs} places: another revision)"));
    }
    Ok((None, vec![line, format!("  patches there are for: {}", labels.join("; "))]))
}

fn fill(sel: &mut [bool], lo: usize, hi: usize, value: bool) {
    let (lo, hi) = (lo.min(sel.len()), hi.min(sel.len()));
    if lo < hi {
        sel[lo..hi].fill(value);
    }
}

/// Put a patch into a plain program whose table is known: (the patched program, the code regions with the
/// patch's own). inst and data are changed in place: in the bytes the patch writes, an instruction is what the
/// patch file lists as one, and the rest is data.
///
/// The game is analyzed BEFORE the patch goes in, not after. A patch that replaces an instruction leaves the
/// literal that instruction read with nothing referring to it, and an analysis of the patched program then tries
/// that literal as the start of the routine behind it (3rd Strike 990512: the two halfwords at 060B88E0).
pub fn lay_patch(
    plain: &[u8],
    inst: &mut [bool],
    data: &mut [bool],
    regions: &[(u32, u32)],
    runs: &[Run],
) -> (Vec<u8>, Vec<(u32, u32)>) {
    let mut img = plain.to_vec();
    let mut regions = regions.to_vec();
    for r in runs {
        let end = r.off + r.new.len();
        let (lo, hi) = (r.off / 2, end / 2);
        if r.off < img.len() {
            let top = end.min(img.len());
            img[r.off..top].copy_from_slice(&r.new[..top - r.off]);
        }
        fill(inst, lo, hi, false);
        for &(o, n) in &r.code {
            fill(inst, (r.off + o) / 2, (r.off + o + n) / 2, true);
        }
        for i in lo.min(data.len())..hi.min(data.len()) {
            data[i] = !inst[i];
        }
        if !r.code.is_empty() {
            regions.push((BASE + r.off as u32, BASE + end as u32));
        }
    }
    regions.sort_unstable();
    // runs that touch, or have only alignment between them, are one
    let mut merged: Vec<(u32, u32)> = Vec::new();
    for (lo, hi) in regions {
        match merged.last_mut() {
            Some(last) if lo <= last.1 + 16 => last.1 = hi.max(last.1),
            _ => merged.push((lo, hi)),
        }
    }
    (img, merged)
}

/// The program with its data plain: decrypted with the game key; a plain or key-0 image as it is.
pub fn as_plain(stored: &[u8], key: Key) -> Vec<u8> {
    match key {
        Key::Plain | Key::Zero => stored.to_vec(),
        Key::Game(k1, k2) => {
            let m = mask_table(BASE, stored.len(), k1, k2);
            let x: Vec<u16> = be16(stored).iter().zip(&m).map(|(a, b)| a ^ b).collect();
            bytes_of(&x)
        }
    }
}

/// `stored` with the changes made in the plain program; the form stays the same.
pub fn with_changes(stored: Vec<u8>, key: Key, changes: &[Change]) -> Result<Vec<u8>, String> {
    if changes.is_empty() {
        return Ok(stored);
    }
    let n = stored.len() / 2;
    // in a key-0 image and in a plain one the changes are made on the stored halfwords: they are data, or
    // (Red Earth's code changes) the image is plain
    let m = match key {
        Key::Game(k1, k2) => mask_table(BASE, stored.len(), k1, k2),
        Key::Plain | Key::Zero => vec![0u16; n],
    };
    let mut s16 = be16(&stored);
    for &(addr, old, new) in changes {
        let i = (addr.wrapping_sub(BASE) / 2) as usize;
        if addr < BASE || i >= s16.len() || i >= m.len() {
            return Err(format!(
                "{addr:08X} is outside the program: not the program these changes were made for; nothing written"
            ));
        }
        let cur = s16[i] ^ m[i];
        if cur != old {
            return Err(format!(
                "{addr:08X} holds {cur:04X}, not {old:04X}: not the program these changes were made for; nothing written"
            ));
        }
        s16[i] = new ^ m[i];
    }
    Ok(bytes_of(&s16))
}

/// `stored` with Darksoft's Makoto fix put in when `want` (it must fit), and a line that says what was found.
pub fn makoto(stored: Vec<u8>, key: Key, want: bool, log: Log) -> Result<Vec<u8>, String> {
    let state = makoto_state(&as_plain(&stored, key));
    if want {
        return match state {
            Makoto::No => Err("--makoto-fix: Darksoft's Makoto fix is for 3rd Strike 990512, and this program is not \
                               that one; nothing written"
                .to_string()),
            Makoto::Applied => {
                log("Makoto fix: in this program already");
                Ok(stored)
            }
            Makoto::Fits => {
                log(
                    "Makoto fix: put in (Darksoft's: 0638FC62 000A -> 000B, and the date the game shows reads 99.05.12)",
                );
                with_changes(stored, key, MAKOTO_FIX)
            }
        };
    }
    match state {
        Makoto::Fits => {
            log("Makoto fix: Darksoft's fix of the Ken vs Makoto reset fits this program (--makoto-fix puts it in)")
        }
        Makoto::Applied => log("Makoto fix: Darksoft's fix of the Ken vs Makoto reset is in this program"),
        Makoto::No => {}
    }
    Ok(stored)
}

/// Print what the program is and which widescreen patch fits it. Returns (stored with Darksoft's changes when
/// asked for, the patch that fits or None).
///
/// ultrabios: Some(true) makes Darksoft's changes; Some(false) says they are not made; None says nothing.
/// patches: a folder with the patch files; None for the ones built in. official: look the program up by checksum.
/// makoto_fix: put in Darksoft's Makoto fix (it must fit).
#[allow(clippy::too_many_arguments)]
pub fn identify(
    game: Option<&str>,
    stored: Vec<u8>,
    key: Key,
    ultrabios: Option<bool>,
    patches: Option<&str>,
    official: bool,
    makoto_fix: bool,
    log: Log,
) -> Result<(Vec<u8>, Option<Patch>), String> {
    let mut stored = stored;
    if official {
        let hash = sha256_hex(&stored);
        match OFFICIAL.iter().find(|(h, _)| *h == hash) {
            Some((_, known)) => log(&format!("recognized: {known}, the official program (checksum)")),
            None => log("recognized: not an official program this knows by checksum (another revision, or changed)"),
        }
    }
    match ultrabios {
        Some(true) => {
            if game.is_none() {
                log(
                    "Darksoft's changes: the game is not known (a plain image and no --game): only the cart ID is looked at",
                );
            }
            let changes = show_changes(game, &stored, key, log);
            stored = with_changes(stored, key, &changes)?;
        }
        Some(false) => log("Darksoft's changes for his BIOS: not made (--no-ultrabios)"),
        None => {}
    }
    let stored = makoto(stored, key, makoto_fix, log)?;
    if key == Key::Zero || game == Some("sfiii2") {
        log(&format!(
            "widescreen patch: none; {} has a wide screen setting of its own",
            if key == Key::Zero { "a key-0 set is 2nd Impact, which" } else { "2nd Impact" }
        ));
        return Ok((stored, None));
    }
    let (patch, lines) = find_patch(&as_plain(&stored, key), patches.filter(|p| !p.is_empty()))?;
    for line in &lines {
        log(line);
    }
    Ok((stored, patch))
}

/// (stored, key, the patch to lay over it) as `analyze_image` takes them: with `apply` the plain program, still
/// unpatched, and the patch `analyze_image` is to lay over it. A program of one SIMM gets an empty second one
/// when the patch reaches into it.
pub fn widescreen(
    stored: Vec<u8>,
    key: Key,
    patch: Option<Patch>,
    apply: bool,
    log: Log,
) -> Result<(Vec<u8>, Key, Option<Patch>), String> {
    if !apply {
        if patch.is_some() {
            log("  not applied (--widescreen applies it)");
        }
        return Ok((stored, key, None));
    }
    let Some(patch) = patch else {
        return Err("--widescreen: no widescreen patch fits this program (see above); nothing written".to_string());
    };
    let mut plain = as_plain(&stored, key);
    let grew = patch.runs.iter().map(|r| r.off + r.new.len()).max().unwrap_or(0) > plain.len();
    if grew && plain.len() < 2 * SIMM {
        plain.resize(2 * SIMM, 0xFF);
    }
    log(&format!(
        "  applied: {} bytes at {} places, {} of its halfwords instructions{}",
        patch.size(),
        patch.runs.len(),
        patch.runs.iter().flat_map(|r| r.code.iter()).map(|&(_, n)| n).sum::<usize>() / 2,
        if grew {
            "; its code is in SIMM 2, which this game does not have: the program is two SIMMs long now"
        } else {
            ""
        }
    ));
    Ok((plain, Key::Plain, Some(patch)))
}

#[derive(Default, Clone, PartialEq, Eq, Debug)]
pub struct IdentifyArgs {
    /// A MAME set (.zip or folder) or a plain program image.
    pub source: String,
    pub game: Option<String>,
    pub rev: Option<String>,
    /// Some(true): look at the program with Darksoft's changes for his BIOS made. Some(false): say they are not
    /// made. None: say nothing about them.
    pub ultrabios: Option<bool>,
    /// A folder with the patch files; None: the ones built in.
    pub patches: Option<String>,
}

/// What `identify` found, for a caller that wants more than the printed lines.
#[derive(Default, Clone, PartialEq, Eq, Debug)]
pub struct Identified {
    /// The widescreen patch that fits the program, when one does.
    pub patch: Option<String>,
    /// Whether Darksoft's Makoto fix fits the program or is in it (as the program is once Darksoft's changes
    /// are made, when they are asked for).
    pub makoto: Option<Makoto>,
}

/// Say what a set (or a plain program image) is, and write nothing.
pub fn cmd_identify(a: &IdentifyArgs, log: Log) -> Result<Identified, String> {
    let source = Path::new(&a.source);
    let given_game = a.game.as_deref().filter(|g| !g.is_empty());
    let patches = a.patches.as_deref();
    if crate::unicd::is_unicd(source) {
        let (stored, gfx, found) = crate::unicd::read_unicd(&a.source)?;
        let name = given_game.or(found);
        let of = match name {
            Some(g) => {
                format!(" of {}", game(g).map(|x| x.title).ok_or_else(|| format!("{g}: not a game this knows"))?)
            }
            None => String::new(),
        };
        log(&format!(
            "{}: a game folder of a UniCD image, a plain (Standard SH2) program{of}; {} graphics chips",
            a.source,
            gfx.len()
        ));
        let (stored, patch) = identify(name, stored, Key::Plain, a.ultrabios, patches, false, false, log)?;
        let makoto = Some(makoto_state(&stored));
        return Ok(Identified { patch: patch.map(|p| p.name.to_string()), makoto });
    }
    if source.is_file() && !crate::pack::is_zip(source) {
        let stored = read_file(&a.source)?;
        if stored.len() != SIMM && stored.len() != 2 * SIMM {
            return Err(format!(
                "{}: a plain program image is 8 or 16 MB; or give a MAME set (.zip or folder)",
                a.source
            ));
        }
        let of = match given_game {
            Some(g) => {
                format!(" of {}", game(g).map(|x| x.title).ok_or_else(|| format!("{g}: not a game this knows"))?)
            }
            None => String::new(),
        };
        log(&format!("{}: taken as a plain (Standard SH2) program{of}", a.source));
        let (stored, patch) = identify(given_game, stored, Key::Plain, a.ultrabios, patches, false, false, log)?;
        let makoto = Some(makoto_state(&stored));
        return Ok(Identified { patch: patch.map(|p| p.name.to_string()), makoto });
    }
    let (pre, stored) = read_set(&a.source, a.rev.as_deref(), log)?;
    let name = given_game.map(str::to_string).unwrap_or_else(|| pre.clone());
    let Some(g) = game(&name) else {
        let all: Vec<&str> = GAMES.iter().map(|g| g.name).collect();
        return Err(format!(
            "chips named \"{pre}\": not a game this knows; say which with --game ({})",
            all.join(", ")
        ));
    };
    let key = match g.key {
        None => Key::Zero,
        Some((k1, k2)) => Key::Game(k1, k2),
    };
    log(&format!(
        "{}: {} program SIMM(s), {}",
        g.title,
        stored.len() / SIMM,
        match g.key {
            None => "stored for key 0 (instructions XORed, data plain)".to_string(),
            Some((k1, k2)) => format!("stored XORed whole with the key {k1:08X} {k2:08X}"),
        }
    ));
    let (stored, patch) = identify(Some(&name), stored, key, a.ultrabios, patches, true, false, log)?;
    let makoto = Some(makoto_state(&as_plain(&stored, key)));
    Ok(Identified { patch: patch.map(|p| p.name.to_string()), makoto })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(off: usize, old: &[u8], new: &[u8], code: &[(usize, usize)]) -> Run {
        Run { off, old: old.to_vec(), new: new.to_vec(), code: code.to_vec() }
    }

    #[test]
    fn the_built_in_patch_files_parse() {
        let patches = load_patches(None).unwrap();
        let names: Vec<&str> = patches.iter().map(|p| p.name).collect();
        assert_eq!(names, WIDESCREEN.iter().map(|w| w.0).collect::<Vec<_>>());
        for p in &patches {
            assert!(!p.runs.is_empty(), "{}", p.name);
            for r in &p.runs {
                assert_eq!(r.old.len(), r.new.len(), "{} at {:X}", p.name, r.off);
                assert!(r.code.iter().all(|&(o, n)| o + n <= r.new.len()), "{} at {:X}", p.name, r.off);
            }
        }
        // Red Earth's patch reaches into SIMM 2, the others stay in what their games have
        let reach = |name: &str| {
            patches.iter().find(|p| p.name == name).unwrap().runs.iter().map(|r| r.off + r.new.len()).max().unwrap()
        };
        assert!(reach("bank1-warzard") > SIMM);
        assert!(reach("bank5-sfiii-3rd-strike") <= 2 * SIMM);
        // a folder that is not there, and a folder without patch files
        let (patch, lines) = find_patch(&[0u8; 16], Some("/no/such/folder")).unwrap();
        assert!(patch.is_none());
        assert_eq!(
            lines,
            vec!["widescreen patch: no patch files here (/no/such/folder); --patches DIR says where they are"]
        );
        assert!(load_patches(Some(env!("CARGO_MANIFEST_DIR"))).unwrap().is_empty());
        assert_eq!(load_patches(Some(concat!(env!("CARGO_MANIFEST_DIR"), "/patches"))).unwrap().len(), 10);
    }

    #[test]
    fn states() {
        let runs = vec![run(4, b"ab", b"XY", &[]), run(SIMM + 2, &[0xFF, 0xFF], b"Q!", &[(0, 2)])];
        let mut one = vec![0u8; 16];
        one[4..6].copy_from_slice(b"ab");
        // the second run lies in a SIMM 2 the image does not have
        assert_eq!(patch_state(&one, &runs), (State::Fits, 2));
        let mut two = vec![0xFFu8; SIMM + 8];
        two[4..6].copy_from_slice(b"ab");
        assert_eq!(patch_state(&two, &runs), (State::Fits, 2));
        two[SIMM + 2] = 0; // neither empty nor the patch's bytes there
        assert_eq!(patch_state(&two, &runs), (State::No, 1));
        two[4..6].copy_from_slice(b"XY");
        two[SIMM + 2..SIMM + 4].copy_from_slice(b"Q!");
        assert_eq!(patch_state(&two, &runs), (State::Applied, 0));
        one[4..6].copy_from_slice(b"zz");
        assert_eq!(patch_state(&one, &runs), (State::No, 1));
    }

    #[test]
    fn laying_a_patch() {
        let plain = vec![0u8; 64];
        let mut inst = vec![true; 32];
        let mut data = vec![false; 32];
        let runs = vec![run(8, &[0; 8], &[1, 2, 3, 4, 5, 6, 7, 8], &[(0, 4)]), run(40, &[0; 4], &[9, 9, 9, 9], &[])];
        let regions = [(BASE, BASE + 4), (BASE + 28, BASE + 32)];
        let (img, merged) = lay_patch(&plain, &mut inst, &mut data, &regions, &runs);
        assert_eq!(&img[8..16], &[1, 2, 3, 4, 5, 6, 7, 8]);
        assert_eq!(&img[40..44], &[9, 9, 9, 9]);
        assert_eq!(&inst[4..8], &[true, true, false, false]); // what the patch lists as instructions
        assert_eq!(&data[4..8], &[false, false, true, true]); // the rest of it is data
        assert_eq!(&inst[20..22], &[false, false]); // a run without code: all data
        assert_eq!(&data[20..22], &[true, true]);
        assert!(inst[3] && inst[8] && !data[3]); // outside the runs nothing changes
        // the run with code joins the region it is 4 bytes behind, and the one 12 bytes behind it; the run
        // without code adds no region
        assert_eq!(merged, vec![(BASE, BASE + 32)]);
    }
}
