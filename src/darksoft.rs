//! Darksoft CPS-3 UltraSIMM image layout, as far as `check --pack` needs it (port of read_program_bank of
//! tools/darksoft.py of the sf3-widescreen project).
//!
//! Program SIMMs 1 and 2 are dual-flash: two files per SIMM (jumper U9 and U10), each 32 MB, 8 banks of 4 MB.
//! A big-endian program word is bswap16(U9 halfword) << 16 | bswap16(U10 halfword). SIMM 1 is 06000000-067FFFFF
//! and SIMM 2 06800000-06FFFFFF of a game's program. "Standard SH2" files hold plain code; "Custom SH2" files
//! (dead security cart) hold the same data with instruction words XORed by the key-0 mask.

use std::path::{Path, PathBuf};

pub const NBANK: usize = 8;
/// Program bytes per SIMM per bank.
const BANK_BYTES: usize = 8 * 1024 * 1024;
/// Each of a SIMM's two files (U9, U10) holds half of every word.
const PROGRAM_FILE_BYTES: u64 = (NBANK * BANK_BYTES / 2) as u64;

/// The single file `dir/<stem>*.bin`. Packs after 2021-01-09 add suffixes to changed files (2021-04-02:
/// SIMM1_Jumper_U9_StandardSH2_WarzardFIX.bin), so files are found by their name up to the suffix.
fn one_file(dir: &Path, stem: &str) -> Result<PathBuf, String> {
    let mut found: Vec<PathBuf> = Vec::new();
    if let Ok(rd) = std::fs::read_dir(dir) {
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            if name.len() >= stem.len() + 4 && name.starts_with(stem) && name.ends_with(".bin") {
                found.push(e.path());
            }
        }
    }
    found.sort();
    if found.len() != 1 {
        let names: Vec<String> =
            found.iter().filter_map(|p| p.file_name().map(|n| n.to_string_lossy().into_owned())).collect();
        return Err(format!(
            "{} should hold one {stem}*.bin file; found {} ({})",
            dir.display(),
            found.len(),
            if names.is_empty() { "none".to_string() } else { names.join(", ") }
        ));
    }
    let size = std::fs::metadata(&found[0]).map(|m| m.len()).map_err(|e| format!("{}: {e}", found[0].display()))?;
    if size != PROGRAM_FILE_BYTES {
        return Err(format!(
            "{} is {size} bytes; a Darksoft program SIMM file is {PROGRAM_FILE_BYTES}",
            found[0].display()
        ));
    }
    Ok(found.remove(0))
}

/// The bank's 16 MB program image (06000000-06FFFFFF) as big-endian bytes, as the files hold it.
/// root: the pack's "SIMM 1-2" folder; kind: "Standard" or "Custom".
pub fn read_program_bank(root: &Path, bank: usize, kind: &str) -> Result<Vec<u8>, String> {
    let dir = root.join(format!("{kind} SH2"));
    let mut out = Vec::with_capacity(2 * BANK_BYTES);
    for simm in [1, 2] {
        let u9 = one_file(&dir, &format!("SIMM{simm}_Jumper_U9_{kind}SH2"))?;
        let u10 = one_file(&dir, &format!("SIMM{simm}_Jumper_U10_{kind}SH2"))?;
        let a = std::fs::read(&u9).map_err(|e| format!("{}: {e}", u9.display()))?;
        let b = std::fs::read(&u10).map_err(|e| format!("{}: {e}", u10.display()))?;
        let words = a.len().min(b.len()) / 2;
        let per = words / NBANK;
        for w in bank * per..(bank + 1) * per {
            // each file holds its halfwords little-endian
            out.extend_from_slice(&[a[2 * w + 1], a[2 * w], b[2 * w + 1], b[2 * w]]);
        }
    }
    Ok(out)
}
