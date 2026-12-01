//! A game folder of one of Darksoft's UniCD images as a source.
//!
//! A UniCD image (UniCD-CPS3_for_standard_SH2_V4*.iso and its sisters) holds one folder per game (NG, WZ, JO, JB,
//! S1, S2; 2nd Impact's files sit in the root), and in it the SIMMs' contents as the BIOS writes them: 10* and 20*
//! are the two program SIMMs (8 MB each, the bytes from 06000000 on), N0* and N1* the two halves of graphics SIMM
//! N. Chip simmN.M of a MAME set is every second byte (from byte M % 2 on) of one 4 MB half of file N<M / 4>: the
//! first half for M % 4 < 2. Held against his UltraSIMM pack of 2021-04-02, the programs of the "standard SH2"
//! images are his Standard banks (plain programs with his changes in them) and those of the "custom SH2" images
//! his Custom banks.

use std::path::{Path, PathBuf};

use crate::crypt::mask_table;
use crate::pack::Chips;
use crate::sh2map::BASE;
use crate::widescreen::SIMM;

/// The title text that says which game a plain program is, tried in this order.
const MARKS: [(&[u8], &str); 6] = [
    (b"3rd STRIKE", "sfiii3"),
    (b"STREET FIGHTER $ 2ND IMPACT", "sfiii2"),
    (b"HERITAGE", "jojoba"),
    (b"VENTURE", "jojo"),
    (b"NEW GENERATION", "sfiii"),
    (b"CAPCOM CO., LTD. 1996 ALL RIGHTS RESERVED.", "redearth"),
];

/// (two-digit file number, path) of the 8 MB SIMM files in a UniCD game folder; empty when it is not one.
fn unicd_files(path: &Path) -> Vec<(String, PathBuf)> {
    let Ok(dir) = std::fs::read_dir(path) else {
        return Vec::new();
    };
    let mut names: Vec<String> = dir.flatten().filter_map(|e| e.file_name().into_string().ok()).collect();
    names.sort();
    let mut out: Vec<(String, PathBuf)> = Vec::new();
    for n in names {
        let b = n.as_bytes();
        let named = b.len() >= 2
            && (b'1'..=b'6').contains(&b[0])
            && (b[1] == b'0' || b[1] == b'1')
            && b.iter().all(u8::is_ascii_alphanumeric);
        let f = path.join(&n);
        if named
            && f.is_file()
            && std::fs::metadata(&f).is_ok_and(|m| m.len() == SIMM as u64)
            && !out.iter().any(|(k, _)| *k == n[..2])
        {
            out.push((n[..2].to_string(), f));
        }
    }
    if out.iter().any(|(k, _)| k == "10") { out } else { Vec::new() }
}

pub fn is_unicd(path: &Path) -> bool {
    !unicd_files(path).is_empty()
}

fn find(hay: &[u8], needle: &[u8]) -> bool {
    hay.windows(needle.len()).any(|w| w == needle)
}

/// (the plain program, 16 MB; the graphics chips; the game by its title text) of a UniCD game folder. Stops for a
/// folder of a "custom SH2" image: its program is in the Custom form.
pub fn read_unicd(path: &str) -> Result<(Vec<u8>, Chips, Option<&'static str>), String> {
    let files = unicd_files(Path::new(path));
    let get = |k: &str| files.iter().find(|(n, _)| n == k).map(|(_, f)| f);
    let read = |f: &PathBuf| std::fs::read(f).map_err(|e| format!("{}: {e}", f.display()));
    let mut program = read(get("10").ok_or_else(|| format!("{path}: not a game folder of a UniCD image"))?)?;
    // a program has thousands of nops (0009); read through the key-0 mask a plain program shows almost none
    let mask = mask_table(BASE, SIMM, 0, 0);
    let (mut plain, mut masked) = (0usize, 0usize);
    for (i, w) in program.as_chunks::<2>().0.iter().enumerate() {
        let v = u16::from_be_bytes([w[0], w[1]]);
        plain += (v == 9) as usize;
        masked += (v ^ mask[i] == 9) as usize;
    }
    if masked > plain {
        return Err(format!(
            "{path}: the program is in the Custom SH2 form (a game folder of a \"custom SH2\" UniCD image). Take \
             the same game from the \"standard SH2\" image: it holds the same program plain, and the Custom form \
             is made from that"
        ));
    }
    let game = MARKS.iter().find(|(mark, _)| find(&program, mark)).map(|&(_, g)| g);
    match get("20") {
        Some(f) => program.extend(read(f)?),
        None => program.resize(2 * SIMM, 0xFF),
    }
    let mut gfx: Chips = Vec::new();
    for n in 3u8..=6 {
        for half in 0u8..2 {
            let Some(f) = get(&format!("{n}{half}")) else {
                continue;
            };
            let d = read(f)?;
            for k in 0u8..4 {
                let part = &d[(k as usize / 2) * 0x40_0000..(k as usize / 2 + 1) * 0x40_0000];
                let chip: Vec<u8> = part.iter().skip(k as usize % 2).step_by(2).copied().collect();
                gfx.push(((n, 4 * half + k), chip));
            }
        }
    }
    Ok((program, gfx, game))
}
