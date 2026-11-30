//! The command `to-mame`: the widescreen game as a MAME NO CD set and, with `mister`, as MiSTer files (port of
//! cmd_to_mame of tools/cps3table.py and of what it uses of tools/cps3sets.py).
//!
//! The facts, and where they come from (cps3sets.py):
//! - Keys: MAME 0.289 src/mame/capcom/cps3.cpp. A NO CD set stores the whole program encrypted: every 32-bit word
//!   XORed with cps3_mask(address, key1, key2), and the BIOS the same way with its byte offset as the address.
//! - Machines (which SIMMs a set has): cps3.cpp machine configs.
//! - Chip layout: a program SIMM is four 2 MB chips, chip i = byte i (from the top) of each big-endian word.
//! - MRA layout: Jotego's jtcores cores/cps3/cfg/mame2mra.toml and the released MRAs in jotego/jtbin. A 32-byte
//!   header (region start offsets in 64 kB units, the key, the decryption mode, the BIOS region field), then
//!   BIOS, SIMM 1, 3, 4, 5, 2, 6.

use crate::crypt::mask_table;
use crate::kit::{BIOS_ID, Makoto, family_code, makoto_state, undo_darksoft_changes};
use crate::pack::{Chips, NBANK, bin_files, is_zip, pack_gfx_read, pack_program_read, read_gfx_chips, suffix};
use crate::sh2map::BASE;
use crate::table::{GAMES, Key, Log, be16, bytes_of, game, read_set};
use crate::widescreen::{SIMM, State, as_plain, identify, load_patches, makoto, patch_state, with_changes};
use std::io::{Read, Write};
use std::path::Path;

/// What the patch makes: the MAME NO CD set that runs that program, and what the MiSTer file says.
struct Conf {
    patch: &'static str,
    mame: &'static str,
    /// The key family: the chip name prefix and the machine.
    key: &'static str,
    eeprom: &'static str,
    id: &'static str,
    year: u16,
    title: &'static str,
    buttons: &'static str,
}

const BUTTONS6: &str = "<buttons names=\"Light Punch,Middle Punch,Heavy Punch,Light Kick,Middle Kick,Heavy Kick,Start,Coin,\
                        Core credits\" default=\"A,B,X,Y,L,R,Start,Select,-\" count=\"6\"/>";
const BUTTONS_JOJO: &str = "<buttons names=\"Light,Middle,Heavy,Stand On,-,-,Start,Coin,Core credits\" \
                            default=\"A,B,X,Y,Start,Select,-\" count=\"4\"/>";

const MAME_SETS: [Conf; 8] = [
    Conf {
        patch: "bank0-sfiii-new-generation",
        mame: "sfiiina",
        key: "sfiii",
        eeprom: "sfiiina",
        id: "sfiiinwo",
        year: 1997,
        title: "Street Fighter III: New Generation",
        buttons: BUTTONS6,
    },
    Conf {
        patch: "bank3-jojos-venture",
        mame: "jojonr2",
        key: "jojo",
        eeprom: "jojon",
        id: "jojowo",
        year: 1998,
        title: "JoJo's Venture",
        buttons: BUTTONS_JOJO,
    },
    Conf {
        patch: "jojos-venture-990128",
        mame: "jojon",
        key: "jojo",
        eeprom: "jojon",
        id: "jojonwo",
        year: 1999,
        title: "JoJo's Venture (990128)",
        buttons: BUTTONS_JOJO,
    },
    Conf {
        patch: "jojos-bizarre-adventure-990927",
        mame: "jojobanr1",
        key: "jojoba",
        eeprom: "jojobanr2",
        id: "jojobanr1wo",
        year: 1999,
        title: "JoJo's Bizarre Adventure: Heritage for the Future (990927)",
        buttons: BUTTONS_JOJO,
    },
    Conf {
        patch: "jojos-bizarre-adventure-991015",
        mame: "jojoban",
        key: "jojoba",
        eeprom: "jojobanr2",
        id: "jojobanwo",
        year: 1999,
        title: "JoJo's Bizarre Adventure: Heritage for the Future (991015)",
        buttons: BUTTONS_JOJO,
    },
    Conf {
        patch: "bank4-jojos-bizarre-adventure",
        mame: "jojobanr2",
        key: "jojoba",
        eeprom: "jojobanr2",
        id: "jojobawo",
        year: 1999,
        title: "JoJo's Bizarre Adventure: Heritage for the Future",
        buttons: BUTTONS_JOJO,
    },
    Conf {
        patch: "bank5-sfiii-3rd-strike",
        mame: "sfiii3nr1",
        key: "sfiii3",
        eeprom: "sfiii3nr1",
        id: "sfiii3wo",
        year: 1999,
        title: "Street Fighter III 3rd Strike: Fight for the Future",
        buttons: BUTTONS6,
    },
    Conf {
        patch: "bank6-sfiii-makoto-fix",
        mame: "sfiii3n",
        key: "sfiii3",
        eeprom: "sfiii3n",
        id: "sfiii3nwo",
        year: 1999,
        title: "Street Fighter III 3rd Strike: Fight for the Future (990608)",
        buttons: BUTTONS6,
    },
];

/// The patches there is no MAME set for, and why.
fn no_mame_set(patch: &str) -> &'static str {
    match patch {
        "bank1-warzard" => {
            "Red Earth's patch keeps its code in SIMM 2, and MAME's Red Earth machine (and the MiSTer core's) has one \
             program SIMM. The app of this project runs Warzard on the 3rd Strike machine instead (README, \"MAME\")."
        }
        _ => {
            "4rd Strike is a hack with graphics of its own, not an official set: the app of this project makes its \
             MAME and MiSTer files from a Darksoft pack (README, \"MAME\")."
        }
    }
}

/// What goes into <out>/mister/README.txt, as the Python tool writes it.
const MISTER_TEXT: &str = include_str!("mister-readme.txt");

/// The 128-byte EEPROM images the jtcps3 MRAs preload, by the set the game is: lines "<set> <256 hex digits>".
const EEPROMS: &str = include_str!("eeprom.txt");

/// NO CD BIOS chips MAME 0.289 knows: (crc, key family, what it is). CD BIOSes would look for a CD drive.
const BIOSES: [(&str, &str, &str); 8] = [
    ("ca2b715f", "sfiii", "New Generation, Asia (sfiiin)"),
    ("73e32463", "sfiii", "New Generation, Asia (sfiiina)"),
    ("7a4f0851", "redearth", "Red Earth, Asia (redearthn)"),
    ("05b4f953", "jojo", "JoJo's Venture, Asia (jojon)"),
    ("4dab19f5", "jojoba", "JoJo's Bizarre Adventure, Japan (jojoban)"),
    ("1ee2d679", "jojoba", "JoJo's Bizarre Adventure, Europe (jojobaner1)"),
    ("1edc6366", "sfiii3", "3rd Strike, Japan (sfiii3n)"),
    ("a12ebcd1", "sfiii3", "3rd Strike, Asia (sfiii3na)"),
];
const BIOS_SIZE: usize = 0x8_0000;

fn bios_name(family: &str) -> &'static str {
    match family {
        "sfiii" => "sfiii_asia_nocd.29f400.u2",
        "jojo" => "jojo_asia_nocd.29f400.u2",
        "jojoba" => "jojoba_japan_nocd.29f400.u2",
        _ => "sfiii3_japan_nocd.29f400.u2",
    }
}

/// MAME machine -> (SIMM, chips); program SIMMs 1-2 have 4 chips, graphics SIMMs 3-6 have 2 or 8.
fn machine(family: &str) -> &'static [(u8, u8)] {
    match family {
        "sfiii" => &[(1, 4), (3, 8), (4, 8), (5, 2)],
        "jojo" => &[(1, 4), (2, 4), (3, 8), (4, 8), (5, 2)],
        "jojoba" => &[(1, 4), (2, 4), (3, 8), (4, 8), (5, 8)],
        _ => &[(1, 4), (2, 4), (3, 8), (4, 8), (5, 8), (6, 8)],
    }
}

fn chips_of(family: &str, simm: u8) -> u8 {
    machine(family).iter().find(|(s, _)| *s == simm).map(|(_, n)| *n).unwrap_or(0)
}

/// SIMM order in the ROM stream after the BIOS; header offsets use this order.
const STREAM: [u8; 6] = [1, 3, 4, 5, 2, 6];

/// The files of a set: (MAME file name, bytes), in the order they were put in.
type Files = Vec<(String, Vec<u8>)>;

fn file<'a>(files: &'a Files, name: &str) -> Result<&'a [u8], String> {
    files.iter().find(|(n, _)| n == name).map(|(_, d)| d.as_slice()).ok_or_else(|| format!("to-mame: no file {name}"))
}

fn crc(data: &[u8]) -> String {
    format!("{:08x}", crc32fast::hash(data))
}

/// MD5 of data, as hex (the MRA's asm_md5).
pub fn md5(data: &[u8]) -> String {
    const S: [u32; 64] = [
        7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 5, 9, 14, 20, 5, 9, 14, 20, 5, 9, 14, 20, 5, 9, 14,
        20, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21, 6,
        10, 15, 21,
    ];
    let k: Vec<u32> = (0..64).map(|i| ((i as f64 + 1.0).sin().abs() * 4294967296.0) as u32).collect();
    let (mut a0, mut b0, mut c0, mut d0) = (0x67452301u32, 0xefcdab89u32, 0x98badcfeu32, 0x10325476u32);
    let mut msg = data.to_vec();
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&((data.len() as u64).wrapping_mul(8)).to_le_bytes());
    for block in msg.as_chunks::<64>().0 {
        let m: Vec<u32> = block.as_chunks::<4>().0.iter().map(|w| u32::from_le_bytes(*w)).collect();
        let (mut a, mut b, mut c, mut d) = (a0, b0, c0, d0);
        for i in 0..64 {
            let (f, g) = match i / 16 {
                0 => ((b & c) | (!b & d), i),
                1 => ((d & b) | (!d & c), (5 * i + 1) % 16),
                2 => (b ^ c ^ d, (3 * i + 5) % 16),
                _ => (c ^ (b | !d), (7 * i) % 16),
            };
            let f = f.wrapping_add(a).wrapping_add(k[i]).wrapping_add(m[g]);
            a = d;
            d = c;
            c = b;
            b = b.wrapping_add(f.rotate_left(S[i]));
        }
        a0 = a0.wrapping_add(a);
        b0 = b0.wrapping_add(b);
        c0 = c0.wrapping_add(c);
        d0 = d0.wrapping_add(d);
    }
    [a0, b0, c0, d0].iter().flat_map(|v| v.to_le_bytes()).map(|b| format!("{b:02x}")).collect()
}

/// Encrypt or decrypt (the same XOR) big-endian bytes at `base` with a game key.
fn crypt_words(data: &[u8], base: u32, key: (u32, u32)) -> Vec<u8> {
    let m = mask_table(base, data.len(), key.0, key.1);
    let x: Vec<u16> = be16(data).iter().zip(&m).map(|(a, b)| a ^ b).collect();
    bytes_of(&x)
}

/// A BIOS chip found in a set: (crc, bytes, file name).
type BiosChip = (&'static str, Vec<u8>, String);

/// (crc, bytes, file name) of the first NO CD BIOS chip of that key family in a MAME set, or None.
fn find_bios(path: &str, family: &str) -> Result<Option<BiosChip>, String> {
    let known = |crc: &str| BIOSES.iter().find(|(c, f, _)| *c == crc && *f == family).map(|(c, _, _)| *c);
    let p = Path::new(path);
    if p.is_dir() {
        let mut names: Vec<String> = Vec::new();
        for e in std::fs::read_dir(p).map_err(|e| format!("{path}: {e}"))?.flatten() {
            let full = e.path();
            if full.is_file() && std::fs::metadata(&full).map(|m| m.len()).unwrap_or(0) == BIOS_SIZE as u64 {
                names.push(e.file_name().to_string_lossy().into_owned());
            }
        }
        names.sort();
        for name in names {
            let data = std::fs::read(p.join(&name)).map_err(|e| format!("{}: {e}", p.join(&name).display()))?;
            if let Some(c) = known(&crc(&data)) {
                return Ok(Some((c, data, name)));
            }
        }
        return Ok(None);
    }
    if !is_zip(p) {
        return Err(format!("{path}: not a folder and not a .zip"));
    }
    let f = std::fs::File::open(p).map_err(|e| format!("{path}: {e}"))?;
    let mut zip = zip::ZipArchive::new(f).map_err(|e| format!("{path}: {e}"))?;
    // (full name, index, crc as the archive lists it), by name
    let mut members: Vec<(String, usize, String)> = Vec::new();
    for i in 0..zip.len() {
        let Ok(entry) = zip.by_index_raw(i) else { continue };
        if entry.size() == BIOS_SIZE as u64 {
            let name = match entry.name() {
                Ok(n) => n.into_owned(),
                Err(_) => String::from_utf8_lossy(entry.name_raw()).into_owned(),
            };
            members.push((name, i, format!("{:08x}", entry.crc32())));
        }
    }
    members.sort();
    for (name, i, listed) in members {
        if let Some(c) = known(&listed) {
            let mut entry = zip.by_index(i).map_err(|e| format!("{name}: {e}"))?;
            let mut data = Vec::new();
            entry.read_to_end(&mut data).map_err(|e| format!("{name}: {e}"))?;
            return Ok(Some((c, data, name.rsplit('/').next().unwrap_or("").to_string())));
        }
    }
    Ok(None)
}

/// A zip with the files by name, each with the same date (1996-12-24 23:32:00), as the Python tool writes it.
fn write_zip(path: &Path, files: &Files) -> Result<(), String> {
    let err = |e: &dyn std::fmt::Display| format!("{}: {e}", path.display());
    let date = zip::DateTime::from_date_and_time(1996, 12, 24, 23, 32, 0).map_err(|e| err(&e))?;
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .compression_level(Some(6))
        .last_modified_time(date);
    let mut sorted: Vec<&(String, Vec<u8>)> = files.iter().collect();
    sorted.sort_by(|a, b| a.0.cmp(&b.0));
    let mut zip = zip::ZipWriter::new(std::fs::File::create(path).map_err(|e| err(&e))?);
    for (name, data) in sorted {
        zip.start_file(name.as_str(), options).map_err(|e| err(&e))?;
        zip.write_all(data).map_err(|e| err(&e))?;
    }
    zip.finish().map_err(|e| err(&e))?;
    Ok(())
}

/// The 32-byte jtcps3 header: start of SIMM 1, 3, 4, 5, 2, 6 after the header in 64 kB units, key, mode 4 (normal
/// decryption), BIOS region field (1 = Red Earth's place).
fn header(family: &str, key: (u32, u32), files: &Files) -> Result<[u8; 32], String> {
    let mut h = [0u8; 32];
    let mut pos = BIOS_SIZE;
    for (i, &simm) in STREAM.iter().enumerate() {
        h[2 * i..2 * i + 2].copy_from_slice(&((pos >> 16) as u16).to_be_bytes());
        for c in 0..chips_of(family, simm) {
            pos += file(files, &format!("{family}-simm{simm}.{c}"))?.len();
        }
    }
    h[0x10..0x14].copy_from_slice(&key.0.to_be_bytes());
    h[0x14..0x18].copy_from_slice(&key.1.to_be_bytes());
    h[0x18] = 4;
    h[0x19] = (family == "redearth") as u8;
    Ok(h)
}

fn hexrows(data: &[u8], indent: &str) -> String {
    data.chunks(8)
        .map(|row| format!("{indent}{}", row.iter().map(|b| format!("{b:02X}")).collect::<Vec<_>>().join(" ")))
        .collect::<Vec<_>>()
        .join("\n")
}

/// The MRA for Jotego's jtcps3 core. origin: who made it and from what, for the comment at the top.
#[allow(clippy::too_many_arguments)]
fn mra_text(
    conf: &Conf,
    title: &str,
    key: (u32, u32),
    zip_name: &str,
    files: &Files,
    asm_md5: &str,
    origin: &str,
) -> Result<String, String> {
    let family = conf.key;
    let bios = bios_name(family);
    let part = |name: &str, map: Option<&str>, indent: &str| -> Result<String, String> {
        let map = map.map(|m| format!(" map=\"{m}\"")).unwrap_or_default();
        Ok(format!("{indent}<part name=\"{name}\" crc=\"{}\"{map}/>", crc(file(files, name)?)))
    };
    let mut lines = vec![
        format!("        <part>\n{}\n        </part>", hexrows(&header(family, key, files)?, &" ".repeat(12))),
        part(bios, None, "        ")?,
    ];
    for simm in STREAM {
        let n = chips_of(family, simm) as usize;
        if n == 0 {
            continue;
        }
        let names: Vec<String> = (0..n).map(|i| format!("{family}-simm{simm}.{i}")).collect();
        if simm <= 2 {
            lines.push("        <interleave output=\"32\">".to_string());
            for (i, m) in [(1, "0001"), (0, "0010"), (3, "0100"), (2, "1000")] {
                lines.push(part(&names[i], Some(m), "            ")?);
            }
            lines.push("        </interleave>".to_string());
        } else {
            for i in (0..n).step_by(2) {
                lines.push("        <interleave output=\"16\">".to_string());
                lines.push(part(&names[i + 1], Some("01"), "            ")?);
                lines.push(part(&names[i], Some("10"), "            ")?);
                lines.push("        </interleave>".to_string());
            }
        }
    }
    let ee = EEPROMS
        .lines()
        .find_map(|l| l.strip_prefix(conf.eeprom).and_then(|r| r.strip_prefix(' ')))
        .ok_or_else(|| format!("to-mame: no EEPROM image for {}", conf.eeprom))?;
    if ee.len() != 256 {
        return Err(format!("to-mame: the EEPROM image for {} is not 128 bytes", conf.eeprom));
    }
    let eerows = ee
        .as_bytes()
        .chunks(32)
        .map(|row| row.chunks(2).map(|b| String::from_utf8_lossy(b).into_owned()).collect::<Vec<_>>().join(" "))
        .collect::<Vec<_>>()
        .join("\n");
    let body = lines.join("\n");
    Ok(format!(
        "<!-- Widescreen hack of {title} for Jotego's jtcps3 core, made by {origin}. Needs {zip_name} in games/mame. -->
<misterromdescription>
    <about author=\"jotego\" webpage=\"https://patreon.com/jotego\" twitter=\"@topapate\" source=\"https://jotego/jtcores\"/>
    <rotation>horizontal</rotation>
    <name>{title} (widescreen)</name>
    <setname>{id}</setname>
    <mameversion>0282</mameversion>
    <year>{year}</year>
    <manufacturer>Capcom</manufacturer>
    <players>2</players>
    <rbf>jtcps3</rbf>
    <joystick>8</joystick>
    <region>World</region>
    <rom index=\"0\" zip=\"{zip_name}\" md5=\"None\" address=\"0x30000000\" asm_md5=\"{asm_md5}\">
{body}
    </rom>
    <rom index=\"17\" zip=\"jtbeta.zip\" md5=\"None\" asm_md5=\"7ecc1117032b37ba8a571c5a05db418c\">
        <part name=\"beta.bin\" crc=\"3df60dfd\"/>
    </rom>
    <rom index=\"2\">
        <part>
{eerows}
</part>
    </rom>
    <nvram index=\"2\" size=\"128\"/>
    <rom index=\"1\">
        <part>00 80</part>
    </rom>
    <switches page_id=\"1\" page_name=\"Switches\" base=\"16\" default=\"ff,ff\">
        <dip name=\"BIOS region\" ids=\"Japan,Asia,Europe,USA,Hispanic,Brazil,Oceania,Original\" bits=\"0,2\"/>
    </switches>
    {buttons}
</misterromdescription>
",
        id = conf.id,
        year = conf.year,
        buttons = conf.buttons,
    ))
}

/// A part of an interleave: (bytes, map).
type Part<'a> = (&'a [u8], &'a str);

/// The value of an attribute in one line of the MRA.
fn attr<'a>(line: &'a str, name: &str) -> Option<&'a str> {
    let start = line.find(&format!(" {name}=\""))? + name.len() + 3;
    let end = start + line[start..].find('"')?;
    Some(&line[start..end])
}

/// ROM index 0 of an MRA as MiSTer builds it, read back from the text of the MRA (the layout `mra_text` writes:
/// parts and interleaves, one element per line). Map strings are read right to left: the last character is the
/// first byte of each output word.
fn assemble(mra: &str, files: &Files) -> Result<Vec<u8>, String> {
    let bad = |what: &str| format!("to-mame: the MRA could not be read back ({what})");
    let mut lines = mra.lines().skip_while(|l| !l.trim_start().starts_with("<rom index=\"0\""));
    lines.next().ok_or_else(|| bad("no ROM index 0"))?;
    let mut out: Vec<u8> = Vec::new();
    // the parts of the interleave being read: (bytes, map), and the bytes of a word
    let mut group: Option<(usize, Vec<Part>)> = None;
    let mut inline = false;
    for line in lines {
        let t = line.trim();
        if inline {
            if t == "</part>" {
                inline = false;
                continue;
            }
            for b in t.split_whitespace() {
                out.push(u8::from_str_radix(b, 16).map_err(|_| bad("a part that is not hex"))?);
            }
        } else if t == "</rom>" {
            return Ok(out);
        } else if t == "<part>" {
            inline = true;
        } else if t.starts_with("<part ") {
            let data = file(files, attr(line, "name").ok_or_else(|| bad("a part without a name"))?)?;
            match &mut group {
                Some((_, parts)) => parts.push((data, attr(line, "map").ok_or_else(|| bad("a part without a map"))?)),
                None => out.extend_from_slice(data),
            }
        } else if t.starts_with("<interleave ") {
            let bits: usize = attr(line, "output").and_then(|v| v.parse().ok()).ok_or_else(|| bad("an interleave"))?;
            group = Some((bits / 8, Vec::new()));
        } else if t == "</interleave>" {
            let (w, parts) = group.take().ok_or_else(|| bad("an interleave"))?;
            let first = parts.first().ok_or_else(|| bad("an empty interleave"))?;
            let per = first.1.chars().filter(|&c| c != '0').count();
            if per == 0 || w == 0 {
                return Err(bad("an interleave"));
            }
            let mut buf = vec![0u8; first.0.len() / per * w];
            for (d, m) in parts {
                let mut pos: Vec<usize> = m
                    .chars()
                    .enumerate()
                    .filter(|&(_, c)| c != '0')
                    .filter_map(|(i, _)| (w - 1).checked_sub(i))
                    .collect();
                pos.sort_unstable();
                let n = pos.len();
                for (j, ps) in pos.into_iter().enumerate() {
                    for (k, &b) in d.iter().skip(j).step_by(n).enumerate() {
                        match buf.get_mut(ps + k * w) {
                            Some(slot) => *slot = b,
                            None => return Err(bad("parts of different sizes")),
                        }
                    }
                }
            }
            out.extend_from_slice(&buf);
        } else {
            return Err(bad("a line this does not know"));
        }
    }
    Err(bad("ROM index 0 does not end"))
}

/// A decrypted CPS-3 BIOS starts with its reset vector (PC in the BIOS) and stack pointer (in main RAM).
fn bios_plain_ok(plain: &[u8]) -> bool {
    let word = |at: usize| plain.get(at..at + 4).map(|b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]));
    match (word(0), word(4)) {
        (Some(pc), Some(sp)) => (pc as usize) < BIOS_SIZE && (0x0200_0000..=0x0208_0000).contains(&sp),
        _ => false,
    }
}

#[derive(Default, Clone)]
pub struct ToMameArgs {
    /// Your MAME set of the game (.zip or folder), or a Darksoft pack folder (with `bank`).
    pub source: String,
    /// The folder to write into.
    pub out: String,
    pub game: Option<String>,
    pub rev: Option<String>,
    /// The bank of the pack, 0 to 7.
    pub bank: Option<i64>,
    /// Which SIMM 5 file of the pack when it has several that differ in the bank.
    pub gfx_variant: Option<String>,
    /// A set of yours to take the NO CD BIOS chip from, when the source has none.
    pub bios: Option<String>,
    /// What to write: "mame", "mister" or "both" (None: "mame", or "both" with `mister`).
    pub format: Option<String>,
    /// The same as format "both".
    pub mister: bool,
    /// Put in Darksoft's fix of the Ken vs Makoto reset (3rd Strike 990512 only).
    pub makoto_fix: bool,
    /// A folder with the patch files; None: the ones built in.
    pub patches: Option<String>,
}

fn nonempty(s: &Option<String>) -> Option<&str> {
    s.as_deref().filter(|x| !x.is_empty())
}

/// Whether a folder is a Darksoft pack: it holds "SIMM 1-2".
fn is_pack(path: &str) -> bool {
    Path::new(path).join("SIMM 1-2").is_dir()
}

/// The bank's graphics chips; where the pack has several files for a SIMM and no variant is named, the files must
/// hold the same bytes for this bank.
fn pack_gfx_for(pack: &str, bank: usize, variant: Option<&str>, log: Log) -> Result<Chips, String> {
    let stem = "SIMM5_Final";
    let vs: Vec<String> =
        bin_files(&Path::new(pack).join("SIMM 3-6"), stem).iter().map(|f| suffix(f, stem).to_string()).collect();
    if variant.is_some() || vs.len() < 2 {
        return pack_gfx_read(pack, bank, variant);
    }
    let mut chips: Vec<Chips> = Vec::new();
    for v in &vs {
        chips.push(pack_gfx_read(pack, bank, Some(v))?);
    }
    if chips[1..].iter().any(|c| *c != chips[0]) {
        return Err(format!(
            "to-mame: the pack has several SIMM 5 files and they differ in bank {bank}: say which with --gfx-variant ({})",
            vs.iter().map(|v| format!("\"{v}\"")).collect::<Vec<_>>().join(", ")
        ));
    }
    log(&format!("graphics: the pack's SIMM 5 files ({}) hold the same bytes for bank {bank}", vs.join(", ")));
    Ok(chips.swap_remove(0))
}

/// (plain program with the widescreen patch, its MAME set, the graphics chips) from bank `bank` of a Darksoft pack:
/// his program with his changes for his BIOS taken out again.
fn pack_for_mame(a: &ToMameArgs, log: Log) -> Result<(Vec<u8>, &'static Conf, Chips), String> {
    if nonempty(&a.game).is_some() || nonempty(&a.rev).is_some() {
        return Err("to-mame: --game and --rev are for a MAME set; a bank of a pack says what it is itself".to_string());
    }
    let bank = match a.bank {
        Some(b) if (0..NBANK as i64).contains(&b) => b as usize,
        _ => return Err("to-mame: a Darksoft pack needs --bank, 0 to 7".to_string()),
    };
    let std_img = pack_program_read(&a.source, bank, "Standard")?;
    log(&format!("{}, bank {bank}: the Standard SH2 program", a.source));
    let patches = match nonempty(&a.patches) {
        None => load_patches(None)?,
        Some(dir) if Path::new(dir).is_dir() => load_patches(Some(dir))?,
        Some(_) => Vec::new(),
    };
    let found = patches.iter().find_map(|p| match patch_state(&std_img, &p.runs).0 {
        s @ (State::Fits | State::Applied) => Some((p, s)),
        State::No => None,
    });
    let Some((patch, state)) = found else {
        return Err(format!(
            "to-mame: no widescreen patch fits bank {bank}, and none is in it; nothing written (to-mame makes the \
             widescreen games only, and 2nd Impact has a wide screen setting of its own; pack-list says what each bank \
             holds)"
        ));
    };
    log(&format!(
        "widescreen patch: {} {} (made for {})",
        patch.name,
        if state == State::Applied { "is already in this program" } else { "fits this program" },
        patch.label
    ));
    let Some(conf) = MAME_SETS.iter().find(|c| c.patch == patch.name) else {
        return Err(format!("to-mame: {} Nothing written", no_mame_set(patch.name)));
    };
    let fam = conf.key;
    let keys = game(fam).and_then(|g| g.key).ok_or_else(|| format!("to-mame: no key for {fam}"))?;
    let mut code: Option<Vec<u8>> = family_code(fam).map(|c| c.to_vec());
    if let Some(bios) = nonempty(&a.bios)
        && let Some((_, data, _)) = find_bios(bios, fam)?
    {
        let plain = crypt_words(&data, 0, keys);
        if let Some(id) = plain.get(BIOS_ID..BIOS_ID + 8)
            && &id[..4] == b"CAP-"
            && id[7] == b'-'
        {
            code = Some(id[4..7].to_vec());
        }
    }
    let Some(code) = code else {
        return Err(format!(
            "to-mame: the BIOS checks the game code in the program's cart ID, and the code of {} is not known here: \
             name a set of yours with its NO CD BIOS chip with --bios, and the code is read from that chip",
            game(fam).map(|g| g.title).unwrap_or(fam)
        ));
    };
    let (changes, notes) = undo_darksoft_changes(fam, &std_img, Some(patch.name), Some(&code));
    log(&format!(
        "Darksoft's changes for his BIOS taken out: {} halfwords{}",
        changes.len(),
        if changes.is_empty() { " (none found)" } else { "" }
    ));
    for line in &notes {
        log(&format!("  {line}"));
    }
    let mut plain = makoto(with_changes(std_img, Key::Plain, &changes)?, Key::Plain, a.makoto_fix, log)?;
    if patch_state(&plain, &patch.runs).0 != state {
        return Err(format!("to-mame: {} no longer fits once his changes are out; nothing written", patch.name));
    }
    if state == State::Fits {
        for r in &patch.runs {
            let end = r.off + r.new.len();
            if end > plain.len() {
                return Err(format!("to-mame: {} reaches past the end of this program", patch.name));
            }
            plain[r.off..end].copy_from_slice(&r.new);
        }
        log(&format!(
            "  applied: {} bytes at {} places",
            patch.runs.iter().map(|r| r.new.len()).sum::<usize>(),
            patch.runs.len()
        ));
    }
    let gfx = pack_gfx_for(&a.source, bank, nonempty(&a.gfx_variant), log)?;
    Ok((plain, conf, gfx))
}

/// " [Makoto fix]" for a program with Darksoft's Makoto fix in it, so its MRA is not named as the one without.
fn makoto_title(plain: &[u8]) -> &'static str {
    if makoto_state(plain) == Makoto::Applied { " [Makoto fix]" } else { "" }
}

/// An official set, or a bank of a Darksoft pack, with the widescreen patch as a MAME NO CD set and as MiSTer files
/// (`format`).
pub fn cmd_to_mame(a: &ToMameArgs, log: Log) -> Result<(), String> {
    let fmt = match (nonempty(&a.format), a.mister) {
        (Some(f), true) if f != "both" => {
            return Err("to-mame: --mister is --format both; leave one of them out".to_string());
        }
        (Some(f @ ("mame" | "mister" | "both")), _) => f,
        (Some(f), _) => {
            return Err(format!("argument --format: invalid choice: '{f}' (choose from mame, mister, both)"));
        }
        (None, true) => "both",
        (None, false) => "mame",
    };
    if is_pack(&a.source) {
        let (plain, conf, gfx) = pack_for_mame(a, log)?;
        let keys = game(conf.key).and_then(|g| g.key).ok_or_else(|| format!("to-mame: no key for {}", conf.key))?;
        let title = format!("{} [Darksoft pack, bank {}]{}", conf.title, a.bank.unwrap_or(0), makoto_title(&plain));
        let origin = format!(
            "tools/cps3table.py from bank {} of your\n     Darksoft pack: his program with his changes for his BIOS taken \
             out and the widescreen patch, the region read from the BIOS",
            a.bank.unwrap_or(0)
        );
        return write_set(a, &plain, conf, keys, gfx, nonempty(&a.bios), fmt, &title, &origin, log);
    }
    if a.bank.is_some() || a.gfx_variant.is_some() {
        return Err(format!(
            "to-mame: --bank and --gfx-variant are for a Darksoft pack, and {} is not one (no \"SIMM 1-2\" in it)",
            a.source
        ));
    }
    let (pre, stored) = read_set(&a.source, a.rev.as_deref(), log)?;
    let name = a.game.clone().filter(|g| !g.is_empty()).unwrap_or_else(|| pre.clone());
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
        stored.len() / SIMM,
        match g.key {
            None => "stored for key 0 (instructions XORed, data plain)".to_string(),
            Some((k1, k2)) => format!("stored XORed whole with the key {k1:08X} {k2:08X}"),
        }
    ));
    let key = match g.key {
        None => Key::Zero,
        Some((k1, k2)) => Key::Game(k1, k2),
    };
    let (stored, patch) = identify(Some(&name), stored, key, None, a.patches.as_deref(), true, a.makoto_fix, log)?;
    let Some(keys) = g.key else {
        return Err(
            "to-mame: nothing to make. 2nd Impact has a wide screen setting of its own; your set is what MAME and \
                    MiSTer run"
                .to_string(),
        );
    };
    let Some(patch) = patch else {
        return Err("to-mame: no widescreen patch fits this program (see above); nothing written".to_string());
    };
    let Some(conf) = MAME_SETS.iter().find(|c| c.patch == patch.name) else {
        return Err(format!("to-mame: {} Nothing written", no_mame_set(patch.name)));
    };
    let fam = conf.key;
    if game(fam).and_then(|x| x.key) != Some(keys) {
        return Err(format!(
            "to-mame: {} is a patch for the {fam} key, and this set is stored with another",
            patch.name
        ));
    }
    let mut plain = as_plain(&stored, key);
    for r in &patch.runs {
        let end = r.off + r.new.len();
        if end > plain.len() {
            return Err(format!("to-mame: {} reaches past the end of this program", patch.name));
        }
        plain[r.off..end].copy_from_slice(&r.new);
    }
    log(&format!(
        "  applied: {} bytes at {} places. Darksoft's changes are not made: the region is read from the BIOS, as in the \
         official game",
        patch.runs.iter().map(|r| r.new.len()).sum::<usize>(),
        patch.runs.len()
    ));
    let gfx = read_gfx_chips(&a.source)?;
    let bios_from = nonempty(&a.bios).unwrap_or(&a.source);
    let title = format!("{} [official program]{}", conf.title, makoto_title(&plain));
    let origin = "tools/cps3table.py from your own\n     set: the official program with the widescreen patch, the region read \
                  from the BIOS";
    write_set(a, &plain, conf, keys, gfx, Some(bios_from), fmt, &title, origin, log)
}

/// The MAME set (fmt "mame" or "both") and the MiSTer files (fmt "mister" or "both") of a plain program with the
/// widescreen patch in it. bios_from: where to look for the NO CD BIOS chip (None: nowhere).
#[allow(clippy::too_many_arguments)]
fn write_set(
    a: &ToMameArgs,
    plain: &[u8],
    conf: &Conf,
    keys: (u32, u32),
    mut gfx: Chips,
    bios_from: Option<&str>,
    fmt: &str,
    title: &str,
    origin: &str,
    log: Log,
) -> Result<(), String> {
    let fam = conf.key;
    let has = |simm: u8| chips_of(fam, simm) != 0;
    if has(2) && plain.len() < 2 * SIMM {
        return Err(format!("to-mame: MAME set {} has two program SIMMs and this set holds one", conf.mame));
    }
    let mut files: Files = Vec::new();
    let put = |files: &mut Files, name: String, data: Vec<u8>| match files.iter_mut().find(|(n, _)| *n == name) {
        Some(slot) => slot.1 = data,
        None => files.push((name, data)),
    };
    let enc = crypt_words(plain, BASE, keys);
    let rows = enc.len() / 4;
    for simm in 1..=2u8 {
        if has(simm) {
            let (lo, hi) = (((simm as usize - 1) * 0x20_0000).min(rows), (simm as usize * 0x20_0000).min(rows));
            for i in 0..4usize {
                let chip: Vec<u8> = (lo..hi).map(|r| enc[4 * r + i]).collect();
                put(&mut files, format!("{fam}-simm{simm}.{i}"), chip);
            }
        }
    }
    for &(simm, n) in machine(fam) {
        for i in 0..(if simm > 2 { n } else { 0 }) {
            let Some(at) = gfx.iter().position(|(c, _)| *c == (simm, i)) else {
                return Err(format!(
                    "to-mame: the set has no graphics chip simm{simm}.{i}, which MAME set {} needs",
                    conf.mame
                ));
            };
            put(&mut files, format!("{fam}-simm{simm}.{i}"), std::mem::take(&mut gfx[at].1));
        }
    }
    let found = match bios_from {
        Some(from) => find_bios(from, fam)?,
        None => None,
    };
    let ones = BIOSES.iter().filter(|(_, f, _)| *f == fam).map(|(_, _, w)| *w).collect::<Vec<&str>>().join(", ");
    match (found, bios_from) {
        (Some((crc, data, member)), from) => {
            put(&mut files, bios_name(fam).to_string(), data);
            let what = BIOSES.iter().find(|(c, _, _)| *c == crc).map(|(_, _, w)| *w).unwrap_or("");
            log(&format!("BIOS: {member} from {} ({what}), written as {}", from.unwrap_or(""), bios_name(fam)));
        }
        (None, Some(from)) if fmt != "mame" => {
            return Err(format!(
                "to-mame: no NO CD BIOS chip of this game in {from}; the MiSTer files need one. Name a set of yours \
                 that has it with --bios ({ones})"
            ));
        }
        (None, None) if fmt != "mame" => {
            return Err(format!(
                "to-mame: the MiSTer files need the NO CD BIOS chip of this game, and a Darksoft pack has none (his \
                 BIOS is his own): name a MAME set of yours that has it with --bios ({ones})"
            ));
        }
        (None, Some(from)) => log(&format!(
            "BIOS: none in {from}; the set is written without one, and MAME then takes the BIOS chip from your own \
             set of the game (give both folders in -rompath), or name a set with --bios"
        )),
        (None, None) => log(
            "BIOS: none (a Darksoft pack has none of the official ones); the set is written without one, and MAME then \
             takes the BIOS chip from your own set of the game (give both folders in -rompath), or name a set with --bios",
        ),
    }
    // the chips must decrypt back to the patched program
    let simm_of = |program: &[u8], simm: u8| -> Vec<u8> {
        let lo = ((simm as usize - 1) * SIMM).min(program.len());
        program[lo..(simm as usize * SIMM).min(program.len())].to_vec()
    };
    for simm in 1..=2u8 {
        if has(simm) {
            let mut enc = vec![0u8; SIMM];
            for i in 0..4usize {
                let chip = file(&files, &format!("{fam}-simm{simm}.{i}"))?;
                for (k, &b) in chip.iter().enumerate().take(SIMM / 4) {
                    enc[4 * k + i] = b;
                }
            }
            if crypt_words(&enc, BASE + (simm as u32 - 1) * SIMM as u32, keys) != simm_of(plain, simm) {
                return Err(
                    "to-mame: internal check failed (the chips do not decrypt to the program); nothing written"
                        .to_string(),
                );
            }
        }
    }
    let io = |p: &Path, e: std::io::Error| format!("{}: {e}", p.display());
    if fmt != "mister" {
        let d = Path::new(&a.out).join("mame");
        std::fs::create_dir_all(&d).map_err(|e| io(&d, e))?;
        let zip_path = d.join(format!("{}.zip", conf.mame));
        write_zip(&zip_path, &files)?;
        log(&format!("written: {} ({} chips; MAME set {})", zip_path.display(), files.len(), conf.mame));
        log(
            "to run it (its OWN nvram folder matters: MAME keeps a copy of the program SIMMs in nvram/<set> and boots from \
             that copy afterwards, so a folder shared with the unpatched game runs whichever was there first):",
        );
        log(&format!("  mame {} -rompath \"{}\" -nvram_directory \"{}/nvram\"", conf.mame, d.display(), d.display()));
        log(
            "MAME says the program chips have wrong checksums; that is expected. Widescreen: service menu (F2), SCREEN \
             MODE, WIDE, save.",
        );
    }
    if fmt == "mame" {
        return Ok(());
    }
    let zname = format!("{}.zip", conf.id);
    let stream = assemble(&mra_text(conf, title, keys, &zname, &files, &"0".repeat(32), origin)?, &files)?;
    let sum = md5(&stream);
    let text = mra_text(conf, title, keys, &zname, &files, &sum, origin)?;
    for simm in 1..=2u8 {
        if has(simm) {
            let k = STREAM.iter().position(|&s| s == simm).unwrap_or(0);
            let at = 32 + ((u16::from_be_bytes([stream[2 * k], stream[2 * k + 1]]) as usize) << 16);
            // program SIMMs go in as 16-bit little endian
            let mut raw: Vec<u8> = stream.get(at..at + SIMM).unwrap_or(&[]).to_vec();
            for pair in raw.as_chunks_mut::<2>().0 {
                pair.swap(0, 1);
            }
            if raw.len() != SIMM
                || crypt_words(&raw, BASE + (simm as u32 - 1) * SIMM as u32, keys) != simm_of(plain, simm)
            {
                return Err("to-mame: internal check failed (the MRA does not assemble to the program)".to_string());
            }
        }
    }
    if !bios_plain_ok(&crypt_words(stream.get(32..32 + BIOS_SIZE).unwrap_or(&[]), 0, keys)) {
        return Err("to-mame: internal check failed (the BIOS in the MRA stream does not decrypt)".to_string());
    }
    let m = Path::new(&a.out).join("mister");
    let zd = m.join("games").join("mame");
    let md = m.join("_Arcade").join("_CPS3 Widescreen");
    std::fs::create_dir_all(&zd).map_err(|e| io(&zd, e))?;
    std::fs::create_dir_all(&md).map_err(|e| io(&md, e))?;
    write_zip(&zd.join(&zname), &files)?;
    let mra =
        md.join(format!("{} (widescreen).mra", title.replace(": ", " - ").replace(" / ", " - ").replace('/', "-")));
    std::fs::write(&mra, text.as_bytes()).map_err(|e| io(&mra, e))?;
    let readme = m.join("README.txt");
    std::fs::write(&readme, MISTER_TEXT.as_bytes()).map_err(|e| io(&readme, e))?;
    log(&format!("written for MiSTer: {}", mra.display()));
    log(&format!(
        "                    {}  (assembles to {:#x} bytes, md5 {sum})",
        zd.join(&zname).display(),
        stream.len()
    ));
    log(&format!("                    {} says where they go on the SD card", readme.display()));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn md5_of_known_texts() {
        assert_eq!(md5(b""), "d41d8cd98f00b204e9800998ecf8427e");
        assert_eq!(md5(b"abc"), "900150983cd24fb0d6963f7d28e17f72");
        assert_eq!(md5(b"The quick brown fox jumps over the lazy dog"), "9e107d9d372bb6826bd81d3542a419d6");
        // more than one block, and a length where the padding needs a block of its own
        assert_eq!(md5(&[b'a'; 55]), "ef1772b6dff9a122358552954ad0df65");
        assert_eq!(md5(&[b'a'; 56]), "3b0c8ac703f828b04c6c197006d17218");
        assert_eq!(md5(&[b'a'; 64]), "014842d480b571495a4a0363793f7367");
        assert_eq!(md5(&[b'a'; 119]), "8a7bd0732ed6a28ce75f6dabc90e1613");
        assert_eq!(
            md5(b"12345678901234567890123456789012345678901234567890123456789012345678901234567890"),
            "57edf4a22be3c955ac49da2e2107b67a"
        );
    }

    #[test]
    fn tables() {
        // every set the tool makes has its EEPROM image (128 bytes) and its machine
        for c in &MAME_SETS {
            let ee = EEPROMS.lines().find_map(|l| l.strip_prefix(c.eeprom).and_then(|r| r.strip_prefix(' '))).unwrap();
            assert_eq!(ee.len(), 256, "{}", c.eeprom);
            assert!(game(c.key).unwrap().key.is_some());
            assert_eq!(chips_of(c.key, 1), 4);
        }
        assert_eq!(chips_of("sfiii", 2), 0);
        assert_eq!(chips_of("sfiii3", 6), 8);
        assert!(MISTER_TEXT.starts_with("Widescreen CPS3 game for MiSTer"));
        assert!(no_mame_set("bank1-warzard").starts_with("Red Earth's patch"));
        assert!(no_mame_set("bank7-sfiii-4rd-strike").starts_with("4rd Strike"));
    }

    /// A stand-in set (no game data): the MRA text assembles to the header, the BIOS and the SIMMs in stream
    /// order, program SIMMs as 16-bit little endian words and graphics chips interleaved in pairs.
    #[test]
    fn the_mra_assembles_to_the_stream() {
        let conf = &MAME_SETS[0]; // New Generation: SIMM 1, 3, 4 (8 chips each) and 5 (2 chips)
        let key = game("sfiii").unwrap().key.unwrap();
        let mut files: Files = vec![(bios_name("sfiii").to_string(), vec![0xB0; 16])];
        for i in 0..4u8 {
            files.push((format!("sfiii-simm1.{i}"), vec![0x10 + i; 4]));
        }
        for (simm, n) in [(3u8, 8u8), (4, 8), (5, 2)] {
            for i in 0..n {
                files.push((format!("sfiii-simm{simm}.{i}"), vec![simm * 16 + i; 2]));
            }
        }
        let text = mra_text(conf, "Test", key, "t.zip", &files, &"0".repeat(32), "a test").unwrap();
        assert!(text.contains("<part name=\"sfiii-simm1.1\" crc=\""));
        assert!(text.contains("<setname>sfiiinwo</setname>"));
        let stream = assemble(&text, &files).unwrap();
        let head = header("sfiii", key, &files).unwrap();
        assert_eq!(&stream[..32], &head);
        assert_eq!(&head[0x10..0x18], &[0xB5, 0xFE, 0x05, 0x3E, 0xFC, 0x03, 0x92, 0x5A]);
        assert_eq!(&stream[32..48], &[0xB0; 16]);
        // SIMM 1: chip 1, 0, 3, 2 of each word
        assert_eq!(&stream[48..56], &[0x11, 0x10, 0x13, 0x12, 0x11, 0x10, 0x13, 0x12]);
        // SIMM 3: chips 1 and 0 interleaved, then 3 and 2, ...
        assert_eq!(&stream[64..72], &[0x31, 0x30, 0x31, 0x30, 0x33, 0x32, 0x33, 0x32]);
        assert_eq!(stream.len(), 32 + 16 + 16 + 16 + 16 + 4);
        assert_eq!(&stream[stream.len() - 4..], &[0x51, 0x50, 0x51, 0x50]);
        assert!(assemble("<misterromdescription></misterromdescription>", &files).is_err());
    }

    #[test]
    fn bios_check() {
        let mut bios = vec![0u8; 16];
        bios[0..4].copy_from_slice(&0x0000_0400u32.to_be_bytes());
        bios[4..8].copy_from_slice(&0x0208_0000u32.to_be_bytes());
        assert!(bios_plain_ok(&bios));
        bios[0] = 0x06;
        assert!(!bios_plain_ok(&bios));
        assert!(!bios_plain_ok(&[0u8; 4]));
    }
}
