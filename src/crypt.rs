//! CPS-3 program encryption mask (MAME's cps3_mask), with the key as a parameter.
//!
//! Darksoft's "Custom SH2" images are for a security cart running key 0 (a "dead" cart re-armed): the SH-2
//! decrypts the words it fetches as instructions, so those halfwords are stored XORed with
//! `mask16(address of their 32-bit word, 0, 0)` and data (literal pools, tables) is stored plain.
//!
//! Port of tools/cps3crypt.py of the sf3-widescreen project.

fn rotxor(val: u16, x: u16) -> u16 {
    let res = val.wrapping_add(val.rotate_left(2));
    res.rotate_left(4) ^ (res & (val ^ x))
}

/// The 16-bit mask for the 32-bit word at `addr` (both halfwords of the word use the same value).
pub fn mask16(addr: u32, key1: u32, key2: u32) -> u16 {
    let addr = (addr & !3) ^ key1;
    let mut v = (addr & 0xFFFF) as u16 ^ 0xFFFF;
    v = rotxor(v, (key2 & 0xFFFF) as u16);
    v ^= ((addr >> 16) & 0xFFFF) as u16 ^ 0xFFFF;
    v = rotxor(v, (key2 >> 16) as u16);
    v ^= (addr & 0xFFFF) as u16 ^ (key2 & 0xFFFF) as u16;
    v
}

/// `mask16` for every halfword of `base .. base + nbytes` (one per halfword).
pub fn mask_table(base: u32, nbytes: usize, key1: u32, key2: u32) -> Vec<u16> {
    let mut out = Vec::with_capacity(nbytes / 4 * 2);
    for i in 0..nbytes / 4 {
        let m = mask16(base.wrapping_add(4 * i as u32), key1, key2);
        out.push(m);
        out.push(m);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Values of mask16 from tools/cps3crypt.py.
    #[test]
    fn mask16_matches_the_python_tool() {
        let cases: [(u32, u32, u32, u16); 7] = [
            (0x06000000, 0x00000000, 0x00000000, 0xFB36),
            (0x06000002, 0x00000000, 0x00000000, 0xFB36),
            (0x06123454, 0x00000000, 0x00000000, 0x44B2),
            (0x06FFFFFC, 0x00000000, 0x00000000, 0x0210),
            (0x06000000, 0xA55432B4, 0x0C129981, 0x4F11),
            (0x0601F50A, 0x9E300AB1, 0xA175B82C, 0xEBD7),
            (0x06800000, 0x23323EE3, 0x03021972, 0xBDE9),
        ];
        for (addr, k1, k2, want) in cases {
            assert_eq!(mask16(addr, k1, k2), want, "mask16({addr:08X}, {k1:08X}, {k2:08X})");
        }
    }

    /// The key-0 table of a 16 MB program: its sum and the number of halfwords whose mask is 0 (numpy's values).
    #[test]
    fn mask_table_of_a_whole_program() {
        let t = mask_table(0x0600_0000, 0x0100_0000, 0, 0);
        assert_eq!(t.len(), 0x80_0000);
        assert_eq!(t.iter().map(|&x| x as u64).sum::<u64>(), 275_471_299_010);
        assert_eq!(t.iter().filter(|&&x| x == 0).count(), 136);
    }
}
