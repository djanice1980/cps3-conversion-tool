//! The `mame` command: a MAME rom folder that runs a Custom SH2 image the way a dead security cart does, and the
//! files of the audit script (port of cmd_mame of tools/cps3table.py).

use crate::sh2map::BASE;
use crate::table::{Log, SetFiles};
use std::path::{Component, Path, PathBuf};

/// The audit script, as the Python tool writes it; @DIR@, @LO@ and @HI@ are filled in.
const AUDIT_LUA: &str = include_str!("audit.lua");

#[derive(Default, Clone)]
pub struct MameArgs {
    /// The Custom SH2 program image.
    pub image: String,
    /// Its `<name>-table.json`.
    pub table: String,
    /// A Custom SH2 (key 0) BIOS, 512 KB.
    pub bios: String,
    /// A set (.zip or folder) with the graphics chips `<name>-simm3.0 ... simm5.7`.
    pub gfx: Option<String>,
    /// A new folder.
    pub out: String,
}

/// The path made absolute and tidied the way Python's os.path.abspath does it (no file system access).
fn abspath(p: &str) -> PathBuf {
    let path = Path::new(p);
    let joined =
        if path.is_absolute() { path.to_path_buf() } else { std::env::current_dir().unwrap_or_default().join(path) };
    let mut out = PathBuf::new();
    for c in joined.components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

fn write(path: &Path, bytes: &[u8]) -> Result<(), String> {
    std::fs::write(path, bytes).map_err(|e| format!("{}: {e}", path.display()))
}

/// `[start, count, ...]` from the table file as one flag per halfword.
fn runs(v: &serde_json::Value, n: usize) -> Result<Vec<bool>, String> {
    let list = v.as_array().ok_or("the table file has a run list that is not a list")?;
    let mut out = vec![false; n];
    for pair in list.as_chunks::<2>().0 {
        let start = pair[0].as_u64().ok_or("the table file has a run that is not a number")? as usize;
        let count = pair[1].as_u64().ok_or("the table file has a run that is not a number")? as usize;
        let (a, b) = (start.min(n), start.saturating_add(count).min(n));
        out[a..b].fill(true);
    }
    Ok(out)
}

/// The graphics chip a name is for: it ends in `-simm<3-5>.<0-7>`.
fn gfx_chip(name: &str) -> Option<(u8, u8)> {
    let b = name.as_bytes();
    if b.len() < 8 {
        return None;
    }
    let t = &b[b.len() - 8..];
    if &t[..5] == b"-simm" && matches!(t[5], b'3'..=b'5') && t[6] == b'.' && matches!(t[7], b'0'..=b'7') {
        Some((t[5] - b'0', t[7] - b'0'))
    } else {
        None
    }
}

pub fn cmd_mame(a: &MameArgs, log: Log) -> Result<(), String> {
    let img = std::fs::read(&a.image).map_err(|e| format!("{}: {e}", a.image))?;
    if img.len() != 0x80_0000 && img.len() != 0x100_0000 {
        return Err(format!("{}: {} bytes; a program image is 8 MB (one SIMM) or 16 MB (two)", a.image, img.len()));
    }
    let text = std::fs::read_to_string(&a.table).map_err(|e| format!("{}: {e}", a.table))?;
    let not_ours = || format!("{}: not a table file written by this version of cps3table", a.table);
    let doc: serde_json::Value = serde_json::from_str(&text).map_err(|_| not_ours())?;
    if doc.get("format").and_then(|v| v.as_str()) != Some("cps3-instruction-table-1") || doc.get("data_runs").is_none()
    {
        return Err(not_ours());
    }
    if doc.get("bytes").and_then(|v| v.as_u64()) != Some(img.len() as u64) {
        return Err("the table was made for an image of another size".to_string());
    }
    let out = abspath(&a.out);
    let shown = out.display().to_string();
    let d = out.join("sfiii2n");
    if out.exists() && std::fs::read_dir(&out).map(|mut r| r.next().is_some()).unwrap_or(true) {
        return Err(format!("{shown} exists and is not empty: give a new folder"));
    }
    std::fs::create_dir_all(&d).map_err(|e| format!("{}: {e}", d.display()))?;
    let blank = vec![0xFFu8; 0x20_0000];
    for simm in 1..=2usize {
        let lo = ((simm - 1) * 0x80_0000).min(img.len());
        let hi = (simm * 0x80_0000).min(img.len());
        let part = &img[lo..hi];
        for k in 0..4 {
            let path = d.join(format!("sfiii2-simm{simm}.{k}"));
            if part.is_empty() {
                write(&path, &blank)?;
            } else {
                let chip: Vec<u8> = part.as_chunks::<4>().0.iter().map(|w| w[k]).collect();
                write(&path, &chip)?;
            }
        }
    }
    let bios = d.join("sfiii2_asia_nocd.29f400.u2");
    std::fs::copy(&a.bios, &bios).map_err(|e| format!("{}: {e}", a.bios))?;
    let mut gfx: Option<SetFiles> = None;
    let mut have: Vec<((u8, u8), String)> = Vec::new();
    if let Some(path) = &a.gfx {
        let files = SetFiles::open(path).ok_or_else(|| format!("{path}: not a folder and not a .zip"))?;
        for n in files.names() {
            if let Some(chip) = gfx_chip(&n) {
                match have.iter_mut().find(|(c, _)| *c == chip) {
                    Some(slot) => slot.1 = n,
                    None => have.push((chip, n)),
                }
            }
        }
        gfx = Some(files);
    }
    for simm in 3..=5u8 {
        for k in 0..8u8 {
            let path = d.join(format!("sfiii2-simm{simm}.{k}"));
            match (have.iter().find(|(c, _)| *c == (simm, k)), gfx.as_mut()) {
                (Some((_, name)), Some(files)) => write(&path, &files.get(name)?)?,
                _ => write(&path, &blank)?,
            }
        }
    }
    let n = img.len() / 2;
    let field = |name: &str| doc.get(name).ok_or_else(not_ours);
    let inst = runs(field("instruction_runs")?, n)?;
    let pad = runs(field("padding_runs")?, n)?;
    let known = runs(field("data_runs")?, n)?;
    let pad_xored = doc.get("padding_stored").and_then(|v| v.as_str()) == Some("xored");
    let stored_inst: Vec<u8> = (0..n).map(|i| (inst[i] || (pad_xored && pad[i])) as u8).collect();
    let mut region = vec![false; n];
    let regions: Vec<(String, String)> = field("code_regions")?
        .as_array()
        .ok_or_else(not_ours)?
        .iter()
        .map(|r| Some((r.get(0)?.as_str()?.to_string(), r.get(1)?.as_str()?.to_string())))
        .collect::<Option<_>>()
        .ok_or_else(not_ours)?;
    for (lo, hi) in &regions {
        let at = |x: &str| {
            u32::from_str_radix(x, 16).ok().and_then(|v| v.checked_sub(BASE)).map(|v| ((v / 2) as usize).min(n))
        };
        let (lo, hi) = (at(lo).ok_or_else(not_ours)?, at(hi).ok_or_else(not_ours)?);
        if lo < hi {
            region[lo..hi].fill(true);
        }
    }
    let bp: Vec<usize> = (0..n).filter(|&i| region[i] && stored_inst[i] == 0 && !known[i]).collect();
    write(&out.join("audit.enc"), &stored_inst)?;
    let mut lines = String::with_capacity(bp.len() * 9);
    for &i in &bp {
        lines.push_str(&format!("{:08X}\n", BASE + 2 * i as u32));
    }
    write(&out.join("audit.bp"), lines.as_bytes())?;
    let (lo, hi) = match (regions.first(), regions.last()) {
        (Some(first), Some(last)) => (first.0.clone(), last.1.clone()),
        _ => return Err(not_ours()),
    };
    let lua = AUDIT_LUA
        .replace("@DIR@", &shown.replace('\\', "/"))
        .replace("@LO@", &format!("0x{lo}"))
        .replace("@HI@", &format!("0x{hi}"));
    write(&out.join("audit.lua"), lua.as_bytes())?;
    log(&format!(
        "{}: BIOS, program ({} SIMM), {} graphics chips{}",
        d.display(),
        img.len() / 0x80_0000,
        have.len(),
        if have.is_empty() { " (none given: the program runs without graphics data)" } else { "" }
    ));
    log(&format!(
        "audit files: {} halfwords stored as instructions, {} breakpoints on the halfwords of the code area that are \
         neither instructions nor data the code is seen to read",
        stored_inst.iter().filter(|&&x| x != 0).count(),
        bp.len()
    ));
    log("to run it:");
    log(&format!("  mame sfiii2n -rompath \"{shown}\""));
    log("to run it with the audit (play, then close MAME; findings in audit.txt):");
    log(&format!("  mame sfiii2n -rompath \"{shown}\" -debug -debugger none -autoboot_script \"{shown}/audit.lua\""));
    log(
        "MAME will say the chips have wrong checksums: that is expected, the set name sfiii2n is only borrowed for its machine (key 0).",
    );
    Ok(())
}
