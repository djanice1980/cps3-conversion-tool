//! What Darksoft changes in a game for his UltraSIMM kit, and the sum bytes of the test menu's SIMM check (port of
//! that block of tools/cps3table.py).
//!
//! Read off his own files (each official program at hand, held against his bank of it). His BIOS (UltraBIOS /
//! SuperBIOS) is laid out like 3rd Strike's and keeps the region its menu selects in RAM.

use crate::crypt::mask_table;
use crate::sh2map::BASE;
use crate::table::{Key, Log, be16, bytes_of, sha256_hex};
use std::collections::BTreeMap;

/// A change to make in a program: (address, old halfword, new halfword).
pub type Change = (u32, u16, u16);

/// The RAM bytes his BIOS menu sets: the region, and the no-CD flag.
const REGION_RAM: u32 = 0x0207_F000;
const NOCD_RAM: u32 = 0x0207_F004;

/// 32-bit literals: the BIOS ROM byte the game reads -> the RAM byte his BIOS menu sets. 3rd Strike (both
/// revisions): region and no-CD flag; 2nd Impact and JoJo HFTF 990927: the region only (those games read the
/// no-CD flag from the BIOS byte, which his BIOS has); Red Earth: its own region address. New Generation and
/// JoJo's Venture: by the same rule as their sister game (no official set and Darksoft file of one revision were
/// at hand to check).
fn literals(game: &str) -> &'static [(u32, u32)] {
    match game {
        "sfiii" | "sfiii2" | "jojo" | "jojoba" => &[(0x0001_FECB, REGION_RAM)],
        "sfiii3" => &[(0x0001_FECB, REGION_RAM), (0x0001_FECC, NOCD_RAM)],
        "redearth" | "warzard" => &[(0x0001_FEDB, REGION_RAM)],
        _ => &[],
    }
}

/// Darksoft's fix of the Ken vs Makoto reset in 3rd Strike 990512 (the game resets when Ken's neutral throw KOs
/// Makoto; Capcom fixed it in 990608, which also changed the game's balance, so tournaments keep 990512). His notes
/// to the UniCD image "..._Unmodified_MakotoFix" (S1, 2019) call it a one-byte fix with two dots added to the date
/// the game shows (99.05.12) so the fixed program can be told apart; the same three halfwords are in bank 5 of his
/// UltraSIMM packs (2021-01-09 and 2021-04-02), which is 990512. His Standard and Custom images hold the same bytes
/// there: data, stored plain. (address, Capcom's halfword, his halfword)
pub const MAKOTO_FIX: &[Change] =
    &[(0x0613D9D4, 0x2030, 0x2E30), (0x0613D9D8, 0x2031, 0x2E31), (0x0638FC62, 0x000A, 0x000B)];

/// Whether the Makoto fix fits a plain program (3rd Strike 990512 as Capcom made it at those places), is in it, or
/// neither.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Makoto {
    Fits,
    Applied,
    No,
}

pub fn makoto_state(plain: &[u8]) -> Makoto {
    let got: Vec<Option<u16>> = MAKOTO_FIX
        .iter()
        .map(|&(a, _, _)| {
            let off = (a - BASE) as usize;
            plain.get(off..off + 2).map(|b| u16::from_be_bytes([b[0], b[1]]))
        })
        .collect();
    if got.iter().zip(MAKOTO_FIX).all(|(g, c)| *g == Some(c.1)) {
        Makoto::Fits
    } else if got.iter().zip(MAKOTO_FIX).all(|(g, c)| *g == Some(c.2)) {
        Makoto::Applied
    } else {
        Makoto::No
    }
}

/// His Warzard fix (the 2021-04-02 pack, file ..._WarzardFIX.bin; not in 2021-01-09): at 060024C0 the call (jsr @r3)
/// to the routine at 0600E864, which writes a command to the CD drive's SCSI controller at 05140000, becomes a nop.
/// An instruction: his Custom file stores the nop encrypted.
pub const WARZARD_FIX: &[Change] = &[(0x060024C0, 0x430B, 0x0009)];

/// Changes of one revision, (address, official halfword, his): made only where every official halfword is there.
fn revision(game: &str) -> &'static [&'static [Change]] {
    match game {
        // Red Earth 961121: the CD-drive routine at 06003AB4 returns at once (rts / nop), the check at 0601F50A
        // always passes (tst r0,r0 -> cmp/eq r0,r0), and the region values are mapped to this BIOS's numbering.
        // Without these the official program stops at "NO CD-ROM DRIVE".
        "redearth" | "warzard" => &[
            &[
                (0x06003AB4, 0xD030, 0x000B),
                (0x06003AB6, 0x6101, 0x0009),
                (0x06010DF4, 0x8802, 0x8808),
                (0x06010E0C, 0x8808, 0x8802),
                (0x06010E14, 0x62DF, 0xE200),
                (0x06010E24, 0xE300, 0xE301),
                (0x060110DE, 0xC90F, 0xE000),
                (0x06011120, 0x8804, 0x8877),
                (0x06011122, 0x8B22, 0x8B5A),
                (0x0601F50A, 0x2008, 0x3000),
            ],
            WARZARD_FIX,
        ],
        // 3rd Strike 990512: his Makoto fix (above)
        "sfiii3" => &[MAKOTO_FIX],
        // JoJo HFTF 990927: an asterisk in the title string. 991015 (he made no version of it): the same halfword
        // of the same string, which sits 0x4C lower there
        "jojoba" => &[&[(0x061C9D5E, 0x2020, 0x202A)], &[(0x061C9D12, 0x2020, 0x202A)]],
        _ => &[],
    }
}

/// Every bank of his pack calls itself CAP-33S-1, as his BIOS does.
const CART_ID: &[u8] = b"33S-1";

/// The test menu's SIMM check (3rd Strike, New Generation, both JoJo games) compares the byte sum of each SIMM
/// with a table in the BIOS; his BIOS keeps 3rd Strike's. He brings SIMM 2 to 6 of every bank to these sums with
/// one byte per SIMM: 06FFEE07 in the program, 1FF703 of the last chip in a graphics SIMM. (SIMM 1 he leaves, and
/// it shows NG with his own files; here it is brought to the table's value with the byte he changes there,
/// 067FEE07.)
pub fn simm_sum(simm: u8) -> u8 {
    match simm {
        1 => 0x3F,
        2 => 0xE9,
        3 => 0xDF,
        4 => 0x8E,
        5 => 0xE1,
        _ => 0x50,
    }
}

/// Where the sum byte is in a program SIMM, and in the last chip of a graphics SIMM.
pub(crate) const SUM_BYTE: usize = 0x7F_EE07;
pub const GFX_SUM_BYTE: usize = 0x1F_F703;
const SIMM: usize = 0x80_0000;

/// (the changes, what they are) for a program whose DATA is plain in `image` (a plain program, or a key-0 image:
/// everything he changes there is data). game: None when it is not known; then only the cart ID is looked at.
pub fn darksoft_changes(game: Option<&str>, image: &[u8]) -> (Vec<Change>, Vec<String>) {
    let p16 = be16(image);
    let mut out: BTreeMap<u32, (u16, u16)> = BTreeMap::new();
    let mut notes: Vec<String> = Vec::new();
    let list = |addrs: &[u32]| addrs.iter().map(|a| format!("{a:08X}")).collect::<Vec<_>>().join(", ");
    let game = game.unwrap_or("");
    for &(old, new) in literals(game) {
        let hits: Vec<u32> = p16
            .as_chunks::<2>()
            .0
            .iter()
            .enumerate()
            .filter(|(_, w)| ((w[0] as u32) << 16 | w[1] as u32) == old)
            .map(|(i, _)| BASE + 4 * i as u32)
            .collect();
        for &a in &hits {
            out.insert(a, ((old >> 16) as u16, (new >> 16) as u16));
            out.insert(a + 2, (old as u16, new as u16));
        }
        if !hits.is_empty() {
            notes.push(format!(
                "{} literal(s) {old:08X} -> {new:08X} ({} from the RAM byte the BIOS menu sets) at {}",
                hits.len(),
                if new == REGION_RAM { "region" } else { "no-CD flag" },
                list(&hits)
            ));
        }
    }
    for group in revision(game) {
        let there = group.iter().all(|&(a, old, _)| {
            let off = (a - BASE) as usize;
            off < image.len() && p16.get(off / 2) == Some(&old)
        });
        if there {
            for &(a, old, new) in group.iter() {
                out.insert(a, (old, new));
            }
            let addrs: Vec<u32> = group.iter().map(|c| c.0).collect();
            if *group == MAKOTO_FIX {
                notes.push(format!(
                    "his Makoto fix (the Ken vs Makoto reset; the date reads 99.05.12): {}",
                    list(&addrs)
                ));
            } else if *group == WARZARD_FIX {
                notes.push(format!(
                    "his Warzard fix of 2021-04-02 (a call that commands the CD drive taken out): {}",
                    list(&addrs)
                ));
            } else {
                notes.push(format!("{} halfword(s) of this revision: {}", group.len(), list(&addrs)));
            }
        }
    }
    let mut base = 0;
    while base < image.len() {
        let off = base + 0x7F_FFE0;
        if image.get(off..off + 4) == Some(b"CAP-".as_slice()) {
            let mut end = off + 4;
            while end < off + 15 && image.get(end).is_some_and(|&b| (0x21..0x7F).contains(&b)) {
                end += 1;
            }
            let code = &image[off + 4..end];
            let mut new = CART_ID.to_vec();
            new.resize(code.len().max(CART_ID.len()), b' ');
            if code.len() >= CART_ID.len()
                && code != new.as_slice()
                && let Some(now) = image.get(off..off + 16)
            {
                let mut patched = now.to_vec();
                patched[4..4 + new.len()].copy_from_slice(&new);
                for k in (0..16).step_by(2) {
                    if patched[k..k + 2] != now[k..k + 2] {
                        out.insert(
                            BASE + (off + k) as u32,
                            (
                                u16::from_be_bytes([now[k], now[k + 1]]),
                                u16::from_be_bytes([patched[k], patched[k + 1]]),
                            ),
                        );
                    }
                }
                notes.push(format!(
                    "cart ID at {:08X}: CAP-{} -> CAP-{}",
                    BASE + off as u32,
                    String::from_utf8_lossy(code),
                    String::from_utf8_lossy(&new)
                ));
            }
        }
        base += SIMM;
    }
    (out.into_iter().map(|(a, (o, n))| (a, o, n)).collect(), notes)
}

/// The cart ID at 067FFFE0 matters at boot: the BIOS compares its first 8 bytes ("CAP-JJM-") with its own ID at 1FEC0
/// and stops at "There is not enough memory installed on the PCB" when they differ (the number after the second dash
/// is not compared). That is why his banks all say 33S-1, the code of his 3rd Strike BIOS. The whole ID of a revision,
/// by the widescreen patch made for it, where an official set of that revision was at hand (read from its program):
const OFFICIAL_CART_ID: [(&str, &[u8]); 5] = [
    ("bank5-sfiii-3rd-strike", b"33S-1"),
    ("bank6-sfiii-makoto-fix", b"33S-2"),
    ("jojos-venture-990128", b"JJK-161"),
    ("jojos-bizarre-adventure-990927", b"JJM-120"),
    ("jojos-bizarre-adventure-991015", b"JJM-121"),
];

/// The game code of each key family, from those programs and their BIOSes. New Generation's is not known here: it
/// is read from the BIOS given (BIOS_ID in the decrypted BIOS).
pub fn family_code(game: &str) -> Option<&'static [u8]> {
    match game {
        "sfiii3" => Some(b"33S"),
        "jojo" => Some(b"JJK"),
        "jojoba" => Some(b"JJM"),
        _ => None,
    }
}

/// Where a BIOS keeps its own cart ID.
pub const BIOS_ID: usize = 0x1_FEC0;

/// Darksoft's changes taken back out of a plain program of his kit, for the official BIOS: ((address, his halfword,
/// official halfword), what they are). The literals and the revision's halfwords by the rules above; the cart ID: the
/// official one of the revision (`patch`: the name of its widescreen patch) where it is known, else the game code
/// `code` (three letters) with his number after it; the sum bytes 067FEE07 and 06FFEE07 back to 00, as every
/// official program of these games has them.
pub fn undo_darksoft_changes(
    game: &str,
    image: &[u8],
    patch: Option<&str>,
    code: Option<&[u8]>,
) -> (Vec<Change>, Vec<String>) {
    let p16 = be16(image);
    let mut out: BTreeMap<u32, (u16, u16)> = BTreeMap::new();
    let mut notes: Vec<String> = Vec::new();
    let list = |addrs: &[u32]| addrs.iter().map(|a| format!("{a:08X}")).collect::<Vec<_>>().join(", ");
    for &(old, new) in literals(game) {
        let hits: Vec<u32> = p16
            .as_chunks::<2>()
            .0
            .iter()
            .enumerate()
            .filter(|(_, w)| ((w[0] as u32) << 16 | w[1] as u32) == new)
            .map(|(i, _)| BASE + 4 * i as u32)
            .collect();
        for &a in &hits {
            out.insert(a, ((new >> 16) as u16, (old >> 16) as u16));
            out.insert(a + 2, (new as u16, old as u16));
        }
        if !hits.is_empty() {
            notes.push(format!(
                "{} literal(s) {new:08X} -> {old:08X} (the {} read from the BIOS again) at {}",
                hits.len(),
                if new == REGION_RAM { "region" } else { "no-CD flag" },
                list(&hits)
            ));
        }
    }
    for group in revision(game) {
        let there = group.iter().all(|&(a, _, his)| {
            let off = (a - BASE) as usize;
            off < image.len() && p16.get(off / 2) == Some(&his)
        });
        if there && *group == MAKOTO_FIX {
            // a fix of the game, not a change for his BIOS: it stays
            notes.push(
                "his Makoto fix kept (a fix of the game, not a change for his BIOS; the date reads 99.05.12)"
                    .to_string(),
            );
        } else if there {
            for &(a, old, his) in group.iter() {
                out.insert(a, (his, old));
            }
            let addrs: Vec<u32> = group.iter().map(|c| c.0).collect();
            notes.push(format!(
                "{} halfword(s) of this revision back to the official ones: {}",
                group.len(),
                list(&addrs)
            ));
        }
    }
    let known = patch.and_then(|p| OFFICIAL_CART_ID.iter().find(|(n, _)| *n == p)).map(|(_, id)| id.to_vec());
    let official: Option<Vec<u8>> = known.clone().or_else(|| {
        code.map(|c| {
            let mut v = c.to_vec();
            v.extend_from_slice(&CART_ID[3..]);
            v
        })
    });
    let mut base = 0;
    while base < image.len() {
        let off = base + 0x7F_FFE0;
        base += SIMM;
        if image.get(off..off + 4) != Some(b"CAP-".as_slice())
            || image.get(off + 4..off + 4 + CART_ID.len()) != Some(CART_ID)
        {
            continue;
        }
        let Some(official) = &official else {
            notes.push(format!(
                "cart ID at {:08X}: CAP-{} left (the game code of this game is not known here)",
                BASE + off as u32,
                String::from_utf8_lossy(CART_ID)
            ));
            continue;
        };
        let Some(now) = image.get(off + 4..off + 4 + official.len()) else { continue };
        let mut padded = CART_ID.to_vec();
        padded.resize(official.len().max(CART_ID.len()), b' ');
        if now == official.as_slice() || now != padded.as_slice() {
            continue;
        }
        for k in (0..official.len() + 4).step_by(2) {
            let a = off + k;
            let was = [image[a], image.get(a + 1).copied().unwrap_or(0)];
            let mut want = was;
            for j in 0..2 {
                if (4..4 + official.len()).contains(&(k + j)) {
                    want[j] = official[k + j - 4];
                }
            }
            if want != was {
                out.insert(BASE + a as u32, (u16::from_be_bytes(was), u16::from_be_bytes(want)));
            }
        }
        notes.push(format!(
            "cart ID at {:08X}: CAP-{} -> CAP-{}{}",
            BASE + off as u32,
            String::from_utf8_lossy(now),
            String::from_utf8_lossy(official),
            if known.is_some() {
                ""
            } else {
                " (the game code the BIOS checks; the number after it is not known here, and the BIOS does not compare it)"
            }
        ));
    }
    for simm in 1..=2usize {
        let off = (simm - 1) * SIMM + SUM_BYTE;
        if off < image.len() && image[off] != 0 {
            let h = p16[(off - 1) / 2];
            out.insert(BASE + off as u32 - 1, (h, h & 0xFF00));
            notes.push(format!("SIMM {simm} sum byte {:08X}: {:02X} -> 00", BASE + off as u32, image[off]));
        }
    }
    (out.into_iter().map(|(a, (o, n))| (a, o, n)).collect(), notes)
}

/// Darksoft's changes for this program, printed; `stored` as dumped.
pub fn show_changes(game: Option<&str>, stored: &[u8], key: Key, log: Log) -> Vec<Change> {
    let (changes, notes) = match key {
        Key::Plain | Key::Zero => darksoft_changes(game, stored),
        Key::Game(k1, k2) => {
            let m = mask_table(BASE, stored.len(), k1, k2);
            let view: Vec<u16> = be16(stored).iter().zip(&m).map(|(a, b)| a ^ b).collect();
            darksoft_changes(game, &bytes_of(&view))
        }
    };
    log(&format!(
        "Darksoft's changes for his BIOS: {} halfwords{}",
        changes.len(),
        if changes.is_empty() { " (nothing to change)" } else { "" }
    ));
    for line in &notes {
        log(&format!("  {line}"));
    }
    changes
}

/// SIMM 1 he does not bring to the table's value, and no rule gives the byte he has at 067FEE07 (his SIMM 1 sums
/// are 4C AD 9C A0 DF 21 04 9D for banks 0 to 7). So his byte is kept here for each of his own SIMM 1 files,
/// Standard and Custom, of the 2021-01-09 pack: SHA-256 of the SIMM 1 program with that byte set to 00 -> his
/// byte.
const DARKSOFT_SIMM1: [(&str, u8); 17] = [
    ("e42487ce75185204db20c5630ffbcbcbf4c05158198acb4993a90bf386059774", 0xFD), // bank 0 New Generation, Standard SH2
    ("be0f6733c026086842fa253fa8730a23bc4688ecbe48fb206015f195b05d19b3", 0x03), // bank 1 Red Earth / Warzard, Standard SH2
    ("7c85c4735a81be23f3c665f28dd06d8dca835ec45e1547378f415fb1c05ffc4c", 0x03), // the same of 2021-04-02 (his Warzard fix)
    ("386ef7eea7a120cca1c0bf0900f0dcc85d5d6a2ccb67d96132d2fa2b0ae2d036", 0xDD), // bank 2 2nd Impact, Standard SH2
    ("cd643fd75daaf75380f8d68eee4038bd4e546cfbac6ff9cc2090597566a1b55c", 0xF6), // bank 3 JoJo's Venture, Standard SH2
    ("6a8c87b03116e17aba7b9bdee71a21806a743a8b6ca107c506f2fcf8fd9f8504", 0xC4), // bank 4 JoJo HFTF, Standard SH2
    ("07bfbe444aaf3779559f8902919fe6828cca5eb7eb729eb8da24bad68762ca89", 0xDB), // bank 5 3rd Strike, Standard SH2
    ("8e48fc68b93bf6141e8ea3e591b0067bfb9c3a4eaf3da9e35e406c76a9218fa6", 0x18), // bank 6 3rd Strike Makoto Fix, Standard SH2
    ("5e46d09d87c54a735eda93aa53da7cdf450261b9ed9bd2d886c52e530136dda5", 0x00), // bank 7 4rd Strike, both files
    ("65ef7ce2057ffe4d0e06f549c9a84d264427422d5e9f10f2afddf338c1c209a6", 0x6C), // bank 0 New Generation, Custom SH2
    ("fae7dc20950876d098afefec24093b594de9f38a8a3602ed1031f546b50f235a", 0x49), // bank 1 Red Earth / Warzard, Custom SH2
    ("5afb8ce2f713b4b42a004ab4371ecc86de5c016619664358c2e610903bfb9a8c", 0x49), // the same of 2021-04-02 (his Warzard fix)
    ("5f7e5b201c14398365f44a8c544a083cb4cd033e91781e2ab6f7b49fa40d4b56", 0x2E), // bank 2 2nd Impact, Custom SH2
    ("7354f1c43240be34cbe500217b673e363d376e6e4da8463790768f275b29239f", 0x86), // bank 3 JoJo's Venture, Custom SH2
    ("db3f5cd22fc7f62684db4d012f3d9cd4d1a46449461c2a99781c43f665d6d519", 0xD1), // bank 4 JoJo HFTF, Custom SH2
    ("39847754edbf21db69c61e643aab60a04d9c719f59e9bf8e44fa7244f12be802", 0xAA), // bank 5 3rd Strike, Custom SH2
    ("99258425f938b677edb61cfb5827f042272504d42be2c3497ed26d8020de51a2", 0x0D), // bank 6 3rd Strike Makoto Fix, Custom SH2
];

/// Bring each program SIMM's byte sum to the BIOS table's value with Darksoft's byte. image: the whole bank
/// (16 MB) as it will be stored. inst: the table, to make sure the byte is not an instruction.
/// simm1_darksoft: SIMM 1 gets his own byte when it is one of his files, and is left alone when it is not.
pub fn fix_program_sums(image: &mut [u8], inst: Option<&[bool]>, log: Log, label: &str, simm1_darksoft: bool) {
    for simm in 1..=2u8 {
        let base = (simm as usize - 1) * SIMM;
        let off = base + SUM_BYTE;
        let addr = BASE + off as u32;
        if inst.and_then(|t| t.get(off / 2)).copied().unwrap_or(false) {
            log(&format!(
                "{label}SIMM {simm}: the sum byte {addr:08X} is an instruction in this program: sum left as it is"
            ));
            continue;
        }
        if off >= image.len() {
            continue;
        }
        let end = (base + SIMM).min(image.len());
        let sum = |bytes: &[u8]| bytes.iter().fold(0u8, |s, &b| s.wrapping_add(b));
        if simm == 1 && simm1_darksoft {
            let mut probe = image[..end].to_vec();
            probe[off] = 0;
            let hash = sha256_hex(&probe);
            match DARKSOFT_SIMM1.iter().find(|(h, _)| *h == hash) {
                None => log(&format!(
                    "{label}SIMM 1: not one of Darksoft's own SIMM 1 files: byte {addr:08X} left as it is ({:02X}, byte \
                     sum {:02X}; the SIMM check will show SIMM 1 NG)",
                    image[off],
                    sum(&image[..end])
                )),
                Some(&(_, his)) => {
                    image[off] = his;
                    log(&format!(
                        "{label}SIMM 1: Darksoft's own byte ({addr:08X} = {his:02X}, byte sum {:02X}): this SIMM 1 is his \
                         file, byte for byte",
                        sum(&image[..end])
                    ));
                }
            }
            continue;
        }
        let was = sum(&image[base..end]);
        let want = simm_sum(simm);
        image[off] = image[off].wrapping_add(want).wrapping_sub(was);
        log(&format!("{label}SIMM {simm}: byte sum {was:02X} -> {want:02X} (byte {addr:08X} = {:02X})", image[off]));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A stand-in program (no game data): zeros with a few planted values.
    fn image(simms: usize) -> Vec<u8> {
        vec![0u8; simms * SIMM]
    }

    fn put(image: &mut [u8], addr: u32, bytes: &[u8]) {
        let off = (addr - BASE) as usize;
        image[off..off + bytes.len()].copy_from_slice(bytes);
    }

    #[test]
    fn literals_revision_and_cart_id() {
        let mut img = image(2);
        put(&mut img, 0x0600_1000, &[0x00, 0x01, 0xFE, 0xCB]); // the region byte of the BIOS
        put(&mut img, 0x0600_2004, &[0x00, 0x01, 0xFE, 0xCC]); // the no-CD flag
        put(&mut img, 0x0600_3002, &[0x00, 0x01, 0xFE, 0xCB]); // not 4-aligned: not a literal
        put(&mut img, 0x067F_FFE0, b"CAP-33S-2\0\0\0\0\0\0\0");
        put(&mut img, 0x06FF_FFE0, b"CAP-33S-1\0\0\0\0\0\0\0"); // already his
        let (changes, notes) = darksoft_changes(Some("sfiii3"), &img);
        assert_eq!(
            changes,
            vec![
                (0x0600_1000, 0x0001, 0x0207),
                (0x0600_1002, 0xFECB, 0xF000),
                (0x0600_2004, 0x0001, 0x0207),
                (0x0600_2006, 0xFECC, 0xF004),
                (0x067F_FFE8, 0x3200, 0x3100),
            ]
        );
        assert_eq!(
            notes,
            vec![
                "1 literal(s) 0001FECB -> 0207F000 (region from the RAM byte the BIOS menu sets) at 06001000",
                "1 literal(s) 0001FECC -> 0207F004 (no-CD flag from the RAM byte the BIOS menu sets) at 06002004",
                "cart ID at 067FFFE0: CAP-33S-2 -> CAP-33S-1",
            ]
        );
        // the game is not known: only the cart ID
        let (changes, notes) = darksoft_changes(None, &img);
        assert_eq!(changes, vec![(0x067F_FFE8, 0x3200, 0x3100)]);
        assert_eq!(notes.len(), 1);
        // a revision's changes are made only where every official halfword is there
        let mut img = image(1);
        put(&mut img, 0x061C_9D5E, &[0x20, 0x20]);
        let (changes, notes) = darksoft_changes(Some("jojoba"), &img);
        assert_eq!(changes, vec![(0x061C_9D5E, 0x2020, 0x202A)]);
        assert_eq!(notes, vec!["1 halfword(s) of this revision: 061C9D5E"]);
        assert!(darksoft_changes(Some("sfiii3"), &img).0.is_empty()); // its addresses are in SIMM 2, not there
        assert!(darksoft_changes(Some("redearth"), &img).0.is_empty());
    }

    /// What darksoft_changes makes, undo_darksoft_changes takes out again (with the game code given).
    #[test]
    fn undo_takes_his_changes_out() {
        let mut img = image(2);
        put(&mut img, 0x0600_1000, &[0x00, 0x01, 0xFE, 0xCB]);
        put(&mut img, 0x0600_2004, &[0x00, 0x01, 0xFE, 0xCC]);
        put(&mut img, 0x0613_D9D4, &[0x20, 0x30, 0x00, 0x00, 0x20, 0x31]);
        put(&mut img, 0x0638_FC62, &[0x00, 0x0A]);
        put(&mut img, 0x067F_FFE0, b"CAP-JJM-120\0\0\0\0\0");
        let mut official = img.clone();
        assert_eq!(makoto_state(&img), Makoto::Fits);
        let (changes, _) = darksoft_changes(Some("sfiii3"), &img);
        for &(a, _, new) in &changes {
            put(&mut img, a, &new.to_be_bytes());
        }
        img[SUM_BYTE] = 0xDB;
        img[SIMM + SUM_BYTE] = 0xAE;
        // the whole ID known by the patch
        let (undo, notes) = undo_darksoft_changes("sfiii3", &img, Some("jojos-bizarre-adventure-990927"), None);
        let mut back = img.clone();
        for &(a, his, old) in &undo {
            let off = (a - BASE) as usize;
            assert_eq!(u16::from_be_bytes([back[off], back[off + 1]]), his);
            back[off..off + 2].copy_from_slice(&old.to_be_bytes());
        }
        // his Makoto fix is a fix of the game, not a change for his BIOS: it stays
        assert_eq!(makoto_state(&img), Makoto::Applied);
        assert_eq!(makoto_state(&back), Makoto::Applied);
        for &(a, _, new) in MAKOTO_FIX {
            put(&mut official, a, &new.to_be_bytes());
        }
        assert_eq!(back, official);
        assert!(notes.iter().any(|n| n.starts_with("his Makoto fix kept")));
        assert!(notes.iter().any(|n| n == "cart ID at 067FFFE0: CAP-33S-1   -> CAP-JJM-120"));
        // only the game code known: the code goes back, his number stays
        let (undo, notes) = undo_darksoft_changes("sfiii3", &img, None, Some(b"JJM"));
        assert!(undo.contains(&(0x067F_FFE4, 0x3333, 0x4A4A)));
        assert!(undo.contains(&(0x067F_FFE6, 0x532D, 0x4D2D)));
        assert!(notes.iter().any(|n| n.starts_with("cart ID at 067FFFE0: CAP-33S-1 -> CAP-JJM-1 (the game code")));
        // nothing known: left, and said so
        let (_, notes) = undo_darksoft_changes("sfiii", &img, None, None);
        assert!(notes.iter().any(|n| n.ends_with("left (the game code of this game is not known here)")));
    }

    #[test]
    fn a_longer_cart_id_is_padded_with_spaces() {
        let mut img = image(1);
        put(&mut img, 0x067F_FFE0, b"CAP-JJM-0AB\0\0\0\0\0");
        let (changes, notes) = darksoft_changes(None, &img);
        assert_eq!(notes, vec!["cart ID at 067FFFE0: CAP-JJM-0AB -> CAP-33S-1  "]);
        assert_eq!(
            changes,
            vec![
                (0x067F_FFE4, 0x4A4A, 0x3333),
                (0x067F_FFE6, 0x4D2D, 0x532D),
                (0x067F_FFE8, 0x3041, 0x3120),
                (0x067F_FFEA, 0x4200, 0x2000),
            ]
        );
        // shorter than his ID: left alone
        let mut img = image(1);
        put(&mut img, 0x067F_FFE0, b"CAP-AB\0\0");
        assert!(darksoft_changes(None, &img).0.is_empty());
    }

    #[test]
    fn program_sums() {
        let mut img = image(2);
        img[5] = 0x11;
        img[SIMM + 9] = 0xF0;
        let mut lines = Vec::new();
        fix_program_sums(&mut img, None, &mut |l: &str| lines.push(l.to_string()), "Standard ", false);
        let sum = |s: &[u8]| s.iter().fold(0u8, |a, &b| a.wrapping_add(b));
        assert_eq!(sum(&img[..SIMM]), 0x3F);
        assert_eq!(sum(&img[SIMM..]), 0xE9);
        assert_eq!(
            lines,
            vec![
                "Standard SIMM 1: byte sum 11 -> 3F (byte 067FEE07 = 2E)",
                "Standard SIMM 2: byte sum F0 -> E9 (byte 06FFEE07 = F9)",
            ]
        );
        // the byte is an instruction in SIMM 1: that sum is left
        let mut img = image(2);
        let mut inst = vec![false; SIMM];
        inst[SUM_BYTE / 2] = true;
        let mut lines = Vec::new();
        fix_program_sums(&mut img, Some(&inst), &mut |l: &str| lines.push(l.to_string()), "Custom   ", false);
        assert_eq!(img[SUM_BYTE], 0);
        assert_eq!(img[SIMM + SUM_BYTE], 0xE9);
        assert_eq!(
            lines[0],
            "Custom   SIMM 1: the sum byte 067FEE07 is an instruction in this program: sum left as it is"
        );
    }
}
