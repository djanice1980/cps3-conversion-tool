//! cps3table: which halfwords of a CPS-3 program are instructions, from a dump of the game alone.
//!
//! A CPS-3 security cart with its key lost ("dead", key 0) and Darksoft's Custom SH2 files work the same way: the
//! CPU XORs a halfword with a mask of its address when it FETCHES it as an instruction and reads data as it is
//! stored. To write a program for such a CPU you need a table that says, halfword by halfword, what is an
//! instruction. This library makes that table and checks an existing one. It needs no play tracing and no
//! emulator.
//!
//! The library has no GUI code. The `cps3table` program (src/main.rs) is its command line and its window.
//!
//! * [`crypt`]: the CPS-3 address mask
//! * [`sh2map`]: the analysis (which halfwords of an SH-2 program are instructions)
//! * [`table`]: the commands `table`, `convert`, `check`, and the files they write
//! * [`mame`]: the command `mame`
//! * [`darksoft`]: reading one bank of a Darksoft pack (`check --pack`)
//! * [`pack`]: the commands `from-darksoft` and `to-darksoft`
//! * [`slots`]: the commands `pack-list`, `slots` (a new pack, slot by slot) and `to-nos` (the files of a cps3-nos kit)
//! * [`widescreen`]: recognizing a program, this project's widescreen patches, the command `identify`
//! * [`tomame`]: the command `to-mame` (the widescreen game as a MAME set and as MiSTer files)
//! * [`unicd`]: a game folder of one of Darksoft's UniCD images as a source
//! * [`kit`]: what Darksoft changes in a game for his UltraSIMM kit, and the sum bytes of the SIMM check

pub mod crypt;
pub mod darksoft;
pub mod kit;
pub mod mame;
pub mod pack;
pub mod sh2map;
pub mod slots;
pub mod table;
pub mod tomame;
pub mod unicd;
pub mod widescreen;
