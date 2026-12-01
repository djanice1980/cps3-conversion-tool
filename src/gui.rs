//! The window: three tabs for the everyday jobs (Build a pack, MAME / MiSTer, cps3-nos) and an Advanced tab with
//! the tools for people who make or check program files. They fill in the arguments of the same commands the
//! command line runs
//! (`cps3table::table::cmd_table`, `cmd_convert`, `cmd_check`, `cps3table::pack::cmd_from_darksoft`,
//! `cmd_to_darksoft`, `cmd_copy_bank`, `cps3table::widescreen::cmd_identify`, `cps3table::tomame::cmd_to_mame`,
//! `cps3table::mame::cmd_mame`, `cps3table::slots::cmd_slots`, `cmd_to_nos`, `cmd_pack_list`). The work runs on a background thread and its report lines arrive over a channel.

use cps3table::kit::Makoto;
use cps3table::mame::{MameArgs, cmd_mame};
use cps3table::pack::{
    CopyBankArgs, FromDarksoftArgs, ToDarksoftArgs, cmd_copy_bank, cmd_from_darksoft, cmd_to_darksoft,
};
use cps3table::slots::{PackListArgs, SlotsArgs, ToNosArgs, cmd_pack_list, cmd_slots, cmd_to_nos};
use cps3table::table::{CheckArgs, ConvertArgs, GAMES, TableArgs, cmd_check, cmd_convert, cmd_table, set_revisions};
use cps3table::tomame::{ToMameArgs, cmd_to_mame};
use cps3table::widescreen::{Identified, IdentifyArgs, cmd_identify};
use eframe::egui;
use std::path::Path;
use std::sync::mpsc;
use std::time::{Duration, Instant};

const ABOUT: &str = "\
This tool builds CPS-3 game files for Darksoft's UltraSIMM kit, for MAME and for the MiSTer, from your own MAME \
sets and Darksoft packs, with the widescreen patch of the CPS3-widescreen project where one fits. The three tabs \
on the left are the everyday jobs; Advanced holds the tools for people who make or check program files.

Words used here: a MAME set is the .zip (or folder) MAME runs a game from, such as sfiii3nr1.zip; it holds the \
chips of Capcom's own game, which this text calls the official program. A Darksoft pack is the folder of his \
UltraSIMM kit that holds \"SIMM 1-2\" (the program files, Standard SH2 and Custom SH2) and \"SIMM 3-6\" (the \
graphics files); each file holds 8 banks, one game per bank (\"slots\" in Build a pack).

BUILD A PACK

Makes a NEW pack folder with the game of your choice in each of the eight slots (banks). The pack to start from is \
only read: the new folder starts as a copy of it (or, without a pack, as eight empty banks), and each slot you choose \
something for then gets that game. A bank of the pack is copied as it is: Standard SH2 program, Custom SH2 program \
and graphics, byte for byte. A set or plain program file of yours is written the way Darksoft writes a game, with his \
changes for his BIOS and the sum bytes unless you untick them (see EDIT A PACK IN PLACE below). \"widescreen\" puts \
the widescreen patch into that slot, and can be ticked only where a patch fits; on a slot left \"as the pack has it\" \
it patches the pack's own bank of that slot. For a bank of the pack its Standard program is taken as it is \
(Darksoft's changes as the pack has them), patched and written again with a table of this tool. A pack with two \
files of one graphics SIMM (2021-04-02) gets every game's graphics in both. \"Makoto fix\" puts in Darksoft's fix of \
the Ken vs Makoto reset of 3rd Strike 990512 (see 3RD STRIKE AND THE MAKOTO FIX below), and can be ticked only where \
it fits and is not in already. A game works in any slot because each \
slot is a full bank of the same address space. \"Show the plan\" writes nothing; \"Make the pack\" makes the new \
folder, which must be new or empty: nothing is ever overwritten. The sets, the patches and the pack's files are all \
checked before the new folder is made; if an error stops the run after that, the report says the folder is \
unfinished: delete it and try again.

MAME / MISTER

Makes the widescreen game for an emulator of the board with its real key: MAME's ordinary machines and the MiSTer \
core (Jotego's jtcps3). The game comes from your MAME set of it, or from one bank of a Darksoft pack. The widescreen \
patch goes in (the run stops when none fits; a bank that has it already is taken as it is), and the program is \
written back encrypted with the game's key: MAME writes <output>/mame/<set>.zip under MAME's own chip names, with the \
graphics and the NO CD BIOS chip; MiSTer writes <output>/mister with an MRA for the jtcps3 core and its zip, and a \
README.txt that says where they go on the SD card. Not for Red Earth (its patch needs a second program SIMM that the \
Red Earth machine lacks) and not for 4rd Strike; 2nd Impact has a wide screen setting of its own.

Darksoft's changes are not made here, and from a pack they are taken out again: his BIOS keeps the region and the \
no-CD flag in RAM that only it fills, and his banks all carry the cart ID CAP-33S-1, while the official BIOS of an \
emulator checks the game code in the cart ID at boot (\"There is not enough memory installed on the PCB\" when it \
differs). So the region is read from the BIOS again, the cart ID gets the game's own code back, and his sum bytes go \
back to 00. His Makoto fix in bank 5 stays: it fixes the game and has nothing to do with his BIOS. From his 3rd Strike \
banks this gives exactly the files a MAME set gives (with \"Put in Darksoft's Makoto fix\" ticked for 990512; bank 6 keeps \
its own graphics). A pack has no official BIOS: the MiSTer files need one from a MAME set of yours, and so does New \
Generation from a pack, because its game code is read from that chip. For MAME alone, MAME can take the BIOS chip \
from your own set of the game (give both folders in -rompath).

3RD STRIKE AND THE MAKOTO FIX

In 3rd Strike 990512 the game resets when Ken's neutral throw KOs Makoto. Capcom fixed it in 990608, which also \
changed the game's balance, so tournaments play 990512 with Darksoft's fix: one halfword of data (0638FC62: 000A \
becomes 000B) and two dots in the date the game shows, which then reads 99.05.12. Bank 5 of his UltraSIMM packs is \
990512 with that fix: the tournament version. Bank 6, which he calls \"Makoto Fix\", is Capcom's 990608. His changes \
for his BIOS put the fix into a 990512 set written into a pack; where they are not made (MAME / MiSTer, or with them \
unticked) the box \"Put in Darksoft's Makoto fix\" does it. It fits 990512 only.

CPS3-NOS

The files of a cps3-nos kit (github.com/herzmx/cps3-nos; NOS10 to NOS60) from a Darksoft pack: the same eight games \
in the same order, in that kit's byte order. Each program SIMM is written twice, as NOS10_Standard / NOS20_Standard \
and NOS10_Custom / NOS20_Custom; you write the pair that fits the CPU of the cartridge. This follows that project's \
description of its files and was checked against its own conversion script; it has not been run on such a kit. \
Build a pack writes them too, for the pack it makes.

ADVANCED

A CPS-3 security cart with its key lost (\"dead\", key 0) and Darksoft's Custom SH2 files work the same way: the CPU \
XORs a halfword with a mask of its address when it fetches it as an instruction, and reads data as it is stored. To \
write a program for such a CPU you need a table that says, halfword by halfword, what is an instruction. The tools \
here make that table, convert and check program files, and change packs in place. They need no play tracing and no \
emulator.

Instruction table. The set is a MAME set that holds the SIMM contents (a NO CD set, or a merged set), as a .zip or a \
folder: the program chips <name>-simm1.0 .. simm1.3 and, where the game has them, <name>-simm2.0 .. simm2.3. Names \
with a revision in them, as in \"sfiii3(__990608)-simm1.0\", are understood; the revision field picks one when a set \
holds several (a part of the name is enough). The game is taken from the chip names unless you choose one.

2nd Impact (sfiii2) is stored for key 0: instructions XORed, data plain. The dump holds the split itself, and the \
tool follows it the way the cart does (a halfword is decoded when it is followed as an instruction, read as stored \
when it is data).

New Generation (sfiii), 3rd Strike (sfiii3), JoJo's Venture (jojo), JoJo HFTF (jojoba) and Red Earth / Warzard \
(redearth) are stored whole XORed with the game's key, instructions and data alike: the dump gives the true \
program and nothing about the split. The program is decrypted and analyzed: every reference is followed (reset \
vectors, branches, calls, pointers to code, switch tables), then the stretches of the code area nothing refers to \
are tried from their start.

Written into the output folder:
  <name>-table.json   the table as runs, with the SHA-256 of the plain program it describes
  <name>-table.bin    the same as a bitmap: one bit per halfword from 06000000 on, most significant bit first, so \
one byte of the table covers 16 bytes of program (1 = instruction)
and with \"also write program images\" the program itself, 16-bit big-endian as the CPU sees it (these files hold \
game data: keep them to yourself):
  <name>-standard.bin   plain, for a board with a standard SH-2
  <name>-custom.bin     instructions XORed with the key-0 mask, for a security cart with key 0

\"Darksoft's changes for his BIOS\" makes, before the table is built, the changes Darksoft makes to a game for \
his UltraSIMM kit, read off his own files: the region is read from the RAM byte his BIOS menu sets (and in 3rd \
Strike the no-CD flag from its RAM byte), the cart ID becomes CAP-33S-1, and for Red Earth 961121 the CD-drive \
check is taken out (without that its official program stops at \"NO CD-ROM DRIVE\" on his BIOS). So table and \
images are those of the program as it sits in a bank of his pack.

As soon as a set is chosen the window says what it is: the game, the revision when the program is one of the \
official ones known by checksum, and whether one of the widescreen patches fits it. The run prints the same lines \
before it starts. \"Apply the widescreen patch\" applies that patch before the table is built, so the table, the \
images and the bank are those of the widescreen game. A patch fits when the program holds, at every place the patch \
changes, exactly the bytes the patch was made against; that is checked first, and the box cannot be ticked when none \
fits. The patches are built into this program; they exist for New Generation 970204, Red Earth / Warzard 961121, \
JoJo's Venture 981202 and 990128, JoJo HFTF 990913, 990927 and 991015, 3rd Strike 990512 and 990608. The patch says \
which of its bytes are instructions; those are taken as they are, the rest of it as data, and the game around it is \
analyzed as always. Red Earth's patch keeps its code in SIMM 2 (06F00000 on), which the game itself does not have: \
its images come out two SIMMs long, and MAME's Red Earth machine, which has one, cannot run them.

Convert a program file. For any program, a patched game or software of your own, as one program file (the bytes \
from 06000000 on as the CPU sees them, 8 or 16 MB). A standard SH-2 runs the plain program and needs no table; only \
the security cart's CPU does. Standard to Custom: the file is a plain (Standard SH2) program; its instructions are \
found, and it is written with them XORed with the key-0 mask (<name>-custom.bin), with the table. Custom to \
Standard: the file is in key-0 (Custom SH2) form; it is followed the way the cart reads it, and written plain \
(<name>-standard.bin), with the table. Standard to Custom is the direction the analysis was measured on. Custom to \
Standard is exact for a program that stores its padding XORed (Capcom's 2nd Impact); for one that stores it plain, \
a table right in front of a routine nothing refers to can lose its last halfwords to that routine (4 to 18 halfwords \
per program in my round trips, 207 for Warzard); the tool says how many such starts it saw, and a data range keeps \
a range as data.

The three hint fields are for the rare program the analysis gets wrong: an entry address is code though nothing \
refers to it; a code range is taken as instructions and a data range as data, whatever the analysis says. \
Addresses are hex, ranges are inclusive (0611C8C0-0611C8C7), one per line.

Check. Compares a Custom SH2 program with its Standard SH2 twin, either one bank of a Darksoft pack (its two \
program files) or two program files of 8 or 16 MB: it lists the instructions the program's own code flow reaches \
that the Custom program stores plain (a security cart would execute garbage there) and the halfwords it stores \
encrypted that are not instructions. A single file of a pack is not a program (each holds half of every word of \
eight games), so for a pack choose the bank.

Edit a pack in place. \"Set or program into a bank\" puts an official set or a plain program of your own into one \
bank of a pack, as the Standard SH2 program, as the Custom SH2 program (its table is made on the way; the hints \
apply) and, from a set, with its graphics chips. It changes the pack's files in place, so it only writes when you \
tick the box for it, and you give it a COPY of your pack. Without the box it is a dry run: everything is read, \
analyzed and reported, and nothing is written. Build a pack does the same into a new folder.

Two things are done as Darksoft does them unless you untick their boxes: his changes to the program (see \
\"Darksoft's changes for his BIOS\" above), and the sum bytes. The test menu's SIMM check compares the byte sum of \
each SIMM with a table in the BIOS (3F E9 DF 8E E1 50 for SIMM 1 to 6); one byte per SIMM is set so the sums fit \
(067FEE07 and 06FFEE07 in the program, 1FF703 of the last chip of a graphics SIMM). For SIMM 2 to 6 this gives his \
own bytes; SIMM 1 he does not bring to the table's value, this does. Official sets put into the banks that hold \
his version of the same program come out byte for byte as his files, that one SIMM 1 byte apart.

SIMM 1's sum byte: \"as the SIMM check expects\" brings its sum to the table's value. \"Darksoft's own byte\" puts \
in the byte he has there when the program is one of his own (the tool knows his SIMM 1 files of the 2021-01-09 \
pack by checksum) and leaves the byte alone when it is not; then the Standard SH2 file made from an official set \
is his file. His Custom SH2 files cannot be made again from a set: they carry his own table, which no analysis \
gives back (2nd Impact apart, whose official dump is the Custom form). For those, and for going back to anything \
of his, use \"Copy a bank from another pack\".

\"Copy a bank from another pack\" copies one bank of a pack into a bank of another pack as it is: the Standard SH2 \
program, the Custom SH2 program and the graphics, byte for byte. With your untouched original pack as the source \
it puts Darksoft's own version of a game back into a pack you have changed; \"all eight banks\" does it for every \
bank, which makes the pack Darksoft's again. Like the part above it only writes when you tick its box, and the \
source pack is only read.

The variant field is for a pack that has several graphics files for one SIMM (2021-04-02: SIMM5_Final_MakotoFIX.bin \
and SIMM5_Final_reTHIRD.bin): the text between \"Final\" and \".bin\", for example _MakotoFIX.

Take a bank apart takes one bank (0 to 7) of a pack apart: the Standard and the Custom program as program files \
(bank<N>-standard.bin, bank<N>-custom.bin), and with a game chosen a folder of MAME chips (the program XORed with \
that game's key, the graphics chips of SIMM 3 to 6), as the bank has them, Darksoft's changes and all. It only reads \
the pack. For the widescreen game in MAME use the MAME / MiSTer tab.

MAME key-0 test makes a folder for MAME's dead-cart machine (sfiii2n) from a Custom program file, its table and a \
key-0 BIOS, and an audit script: run with it, MAME reports every halfword the CPU executed that the table does not \
call an instruction (EXEC) and every instruction halfword the program read as data (READ). The report says how to \
start MAME with it.

HOW SURE IS THE TABLE?

Measured on 2nd Impact, the one game whose official dump holds Capcom's own split: the analysis of the decrypted \
program finds exactly the instructions the cart reading finds (448,407; none wrong, none missed). What no analysis \
can promise is code that is reached only through an address computed at run time and that also fails to explore \
cleanly from its start; and no table is proven until a real board has run the game.

The command line does the same and more (cps3table --help).";

/// The main tabs: the everyday jobs, and "Advanced" for the tools that serve people who make or check program files.
#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum Tab {
    #[default]
    Slots,
    Mame,
    Nos,
    Advanced,
}

/// The parts of the Advanced tab.
#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum Adv {
    #[default]
    Table,
    Convert,
    Check,
    PackEdit,
    Apart,
    KeyZero,
}

/// What the MAME / MiSTer tab writes.
#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum Format {
    #[default]
    Mame,
    Mister,
    Both,
}

impl Format {
    fn arg(self) -> &'static str {
        match self {
            Format::Mame => "mame",
            Format::Mister => "mister",
            Format::Both => "both",
        }
    }
}

enum Job {
    Table(TableArgs),
    Convert(ConvertArgs),
    Check(CheckArgs),
    FromDarksoft(FromDarksoftArgs),
    ToDarksoft(ToDarksoftArgs),
    CopyBank(CopyBankArgs),
    ToMame(ToMameArgs),
    Mame(MameArgs),
    Slots(SlotsArgs),
    ToNos(ToNosArgs),
}

enum Msg {
    Line(String),
    Done(Result<(), String>),
}

/// How long the fields must stand before the program is looked at again (a path is typed letter by letter).
const SETTLE: Duration = Duration::from_millis(400);

/// What `identify` says about the source of one tab: asked again, on a thread of its own, whenever the source,
/// the revision, the game or the Darksoft-changes box changes.
#[derive(Default)]
struct Recognition {
    /// What the fields hold now (None: no source, or one that is not there).
    wanted: Option<IdentifyArgs>,
    /// When `wanted` last changed.
    changed: Option<Instant>,
    /// What the lines below are the answer to.
    answered: Option<IdentifyArgs>,
    /// The lines to show: "recognized: ...", "widescreen patch: ...", in the command line's words.
    lines: Vec<String>,
    /// A widescreen patch fits the program.
    fits: bool,
    /// Whether Darksoft's Makoto fix fits the program or is in it.
    makoto: Option<Makoto>,
    /// The answer that is on its way.
    rx: Option<mpsc::Receiver<RecAnswer>>,
}

/// (what was asked, the lines to show, a widescreen patch fits, the Makoto fix)
type RecAnswer = (IdentifyArgs, Vec<String>, bool, Option<Makoto>);

/// What to ask `identify` for the fields of a tab; None without a source that is there.
fn question(source: &str, rev: &str, game: usize, ultrabios: Option<bool>) -> Option<IdentifyArgs> {
    let source = source.trim();
    if source.is_empty() || !Path::new(source).exists() {
        return None;
    }
    Some(IdentifyArgs { source: source.to_string(), game: game_name(game), rev: given(rev), ultrabios, patches: None })
}

/// The lines of `identify` to show next to the source, whether a widescreen patch fits, and the Makoto fix.
fn recognition_lines(
    source: &str,
    lines: &[String],
    result: Result<Identified, String>,
) -> (Vec<String>, bool, Option<Makoto>) {
    let mut shown = Vec::new();
    let mut patch_lines = false;
    let plain = format!("{source}: taken as a plain (Standard SH2) program");
    let unicd = format!("{source}: a game folder of a UniCD image");
    for line in lines {
        if line.starts_with("recognized: ") {
            shown.push(line.clone());
            patch_lines = false;
        } else if line.starts_with("widescreen patch: ") {
            shown.push(line.clone());
            patch_lines = true;
        } else if line.starts_with("Makoto fix: ") {
            shown.push(line.clone());
            patch_lines = false;
        } else if patch_lines && line.starts_with("  ") {
            shown.push(line.clone()); // "  patches there are for: ..."
        } else if line.starts_with(&plain) || line.starts_with(&unicd) {
            shown.push(line[source.len() + 2..].to_string());
            patch_lines = false;
        } else {
            patch_lines = false;
        }
    }
    match result {
        Ok(found) => (shown, found.patch.is_some(), found.makoto),
        Err(e) => {
            shown.push(e);
            (shown, false, None)
        }
    }
}

impl Recognition {
    /// Call on every frame with what the fields hold. Starts `identify` when they have changed and stood for a
    /// moment (and no job is running), and takes its answer in. Returns true when the source itself changed.
    fn update(&mut self, want: Option<IdentifyArgs>, busy: bool, ctx: &egui::Context) -> bool {
        let mut source_changed = false;
        if want != self.wanted {
            source_changed = want.as_ref().map(|a| &a.source) != self.wanted.as_ref().map(|a| &a.source);
            self.wanted = want;
            self.changed = Some(Instant::now());
        }
        if let Some(rx) = &self.rx {
            match rx.try_recv() {
                Ok((asked, lines, fits, makoto)) => {
                    self.rx = None;
                    self.answered = Some(asked);
                    self.lines = lines;
                    self.fits = fits;
                    self.makoto = makoto;
                }
                Err(mpsc::TryRecvError::Empty) => {}
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.rx = None;
                    self.answered = self.wanted.clone();
                    self.lines = vec!["the program could not be looked at".to_string()];
                    self.fits = false;
                    self.makoto = None;
                }
            }
        }
        if self.rx.is_none()
            && self.wanted != self.answered
            && let Some(args) = self.wanted.clone()
        {
            if busy || self.changed.is_some_and(|t| t.elapsed() < SETTLE) {
                ctx.request_repaint_after(Duration::from_millis(100));
            } else {
                let (tx, rx) = mpsc::channel();
                self.rx = Some(rx);
                let ctx = ctx.clone();
                std::thread::spawn(move || {
                    let mut lines: Vec<String> = Vec::new();
                    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                        cmd_identify(&args, &mut |line: &str| lines.push(line.to_string()))
                    }));
                    let result = match result {
                        Ok(r) => r,
                        Err(p) => Err(format!("internal error: {}", panic_text(p))),
                    };
                    let (shown, fits, makoto) = recognition_lines(&args.source, &lines, result);
                    let _ = tx.send((args, shown, fits, makoto));
                    ctx.request_repaint();
                });
            }
        }
        source_changed
    }

    /// The lines shown are the answer to what the fields hold now.
    fn current(&self) -> bool {
        self.wanted.is_some() && self.wanted == self.answered
    }

    /// The lines, and below them the box "Apply the widescreen patch", which can be ticked only when a patch fits.
    fn show(&self, ui: &mut egui::Ui, source: &str, tick: &mut bool) {
        self.show_lines(ui, source);
        let fits = self.current() && self.fits;
        if self.wanted.is_none() || (self.current() && !self.fits) {
            *tick = false;
        }
        ui.add_enabled(fits, egui::Checkbox::new(tick, "Apply the widescreen patch")).on_disabled_hover_text(
            "Only when a widescreen patch fits the loaded program; the line above says whether one does.",
        );
    }

    /// The box "Put in Darksoft's Makoto fix", which can be ticked only when the fix fits the loaded program.
    fn show_makoto(&self, ui: &mut egui::Ui, tick: &mut bool) {
        let fits = self.current() && self.makoto == Some(Makoto::Fits);
        if self.wanted.is_none() || (self.current() && !fits) {
            *tick = false;
        }
        ui.add_enabled(fits, egui::Checkbox::new(tick, MAKOTO_BOX)).on_hover_text(MAKOTO_HOVER).on_disabled_hover_text(
            "Only for 3rd Strike 990512 without the fix; the lines above say whether it fits or is in already.",
        );
    }

    /// The lines that say what the program is and whether a widescreen patch fits it.
    fn show_lines(&self, ui: &mut egui::Ui, source: &str) {
        if self.wanted.is_none() {
            ui.weak(if source.trim().is_empty() {
                "What the program is, and whether a widescreen patch fits it, is shown here once a source is chosen."
            } else {
                "No such file or folder."
            });
        } else if !self.current() {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.weak("looking at the program");
            });
        } else {
            for line in &self.lines {
                ui.label(line);
            }
        }
    }
}

/// The Makoto fix box: its words, and what it does.
const MAKOTO_BOX: &str = "Put in Darksoft's Makoto fix (the Ken vs Makoto reset of 3rd Strike 990512)";
const MAKOTO_HOVER: &str = "In 3rd Strike 990512 the game resets when Ken's neutral throw KOs Makoto. Capcom fixed it in \
    990608, which also changed the balance, so tournaments play 990512 with Darksoft's fix: one halfword of data, \
    and the date the game shows reads 99.05.12. His changes for his BIOS put it in too (his bank 5 has it).";

/// What `pack-list` says about the pack of the Slots tab: asked again, on a thread of its own, whenever the
/// folder changes.
#[derive(Default)]
struct PackInfo {
    /// The folder the field holds now (None: none, or one that is not there).
    wanted: Option<String>,
    /// When `wanted` last changed.
    changed: Option<Instant>,
    /// The folder the banks below are of.
    answered: Option<String>,
    /// Per bank: what it holds, whether a widescreen patch fits it, and the Makoto fix. Empty when the pack could
    /// not be read.
    banks: Vec<(String, bool, Makoto)>,
    /// Why the pack could not be read.
    error: Option<String>,
    /// The answer that is on its way.
    rx: Option<mpsc::Receiver<PackAnswer>>,
}

/// (the folder, its banks or why they could not be read)
type PackAnswer = (String, Result<Vec<(String, bool, Makoto)>, String>);

impl PackInfo {
    /// Call on every frame with the folder the field holds. Starts `pack-list` when it has changed and stood for
    /// a moment (and no job is running), and takes its answer in.
    fn update(&mut self, want: Option<String>, busy: bool, ctx: &egui::Context) {
        if want != self.wanted {
            self.wanted = want;
            self.changed = Some(Instant::now());
        }
        if let Some(rx) = &self.rx {
            match rx.try_recv() {
                Ok((pack, result)) => {
                    self.rx = None;
                    self.answered = Some(pack);
                    match result {
                        Ok(banks) => (self.banks, self.error) = (banks, None),
                        Err(e) => (self.banks, self.error) = (Vec::new(), Some(e)),
                    }
                }
                Err(mpsc::TryRecvError::Empty) => {}
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.rx = None;
                    self.answered = self.wanted.clone();
                    (self.banks, self.error) = (Vec::new(), Some("the pack could not be looked at".to_string()));
                }
            }
        }
        if self.rx.is_none()
            && self.wanted != self.answered
            && let Some(pack) = self.wanted.clone()
        {
            if busy || self.changed.is_some_and(|t| t.elapsed() < SETTLE) {
                ctx.request_repaint_after(Duration::from_millis(100));
            } else {
                let (tx, rx) = mpsc::channel();
                self.rx = Some(rx);
                let ctx = ctx.clone();
                std::thread::spawn(move || {
                    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                        cmd_pack_list(&PackListArgs { pack: pack.clone(), patches: None }, &mut |_: &str| {})
                    }));
                    let result = match result {
                        Ok(r) => r,
                        Err(p) => Err(format!("internal error: {}", panic_text(p))),
                    };
                    let _ = tx.send((pack, result));
                    ctx.request_repaint();
                });
            }
        }
    }

    /// The banks shown are those of the folder the field holds now.
    fn current(&self) -> bool {
        self.wanted.is_some() && self.wanted == self.answered
    }
}

/// A set (or plain image) added in the Slots tab, and what the tool recognizes it as.
#[derive(Default)]
struct OwnSet {
    path: String,
    rec: Recognition,
    /// The revisions of its program, when it is a merged set that holds several (as `read_set` names them).
    revs: Vec<String>,
    /// The one the user picked; nothing is picked for them.
    rev: Option<String>,
}

/// How a revision name of a merged set is shown.
fn revision_label(name: &str) -> &str {
    if name.is_empty() { "the chips with no revision in their names" } else { name }
}

impl OwnSet {
    /// The file name, for the lists.
    fn name(&self) -> String {
        Path::new(&self.path).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| self.path.clone())
    }

    /// The --rev text that picks the chosen revision: its name, which no other name holds; for the chips with no
    /// revision in their names a text that no named revision holds ("()"), so `read_set` falls back to them.
    fn rev_text(&self) -> Option<String> {
        self.rev.as_ref().map(|r| if r.is_empty() { "()".to_string() } else { r.clone() })
    }

    /// What the tool recognizes it as, in one line.
    fn what(&self) -> String {
        if !self.revs.is_empty() && self.rev.is_none() {
            return "holds several revisions: choose one".to_string();
        }
        if !self.rec.current() {
            return if Path::new(&self.path).exists() { "looking at the program" } else { "no such file or folder" }
                .to_string();
        }
        match self.rec.lines.first() {
            Some(line) => line.strip_prefix("recognized: ").unwrap_or(line).to_string(),
            None => "nothing known".to_string(),
        }
    }

    /// The line that says whether a widescreen patch fits.
    fn patch_line(&self) -> Option<&str> {
        if !self.rec.current() {
            return None;
        }
        self.rec.lines.iter().map(String::as_str).find(|l| l.starts_with("widescreen patch: "))
    }
}

/// What goes into a slot of the new pack.
#[derive(Clone, PartialEq, Eq, Default, Debug)]
enum SlotChoice {
    /// As the pack has it, or empty when there is no pack.
    #[default]
    Keep,
    /// A bank of the pack.
    Bank(usize),
    /// One of the sets added, by its path.
    Set(String),
}

#[derive(Default)]
struct App {
    tab: Tab,
    adv: Adv,
    // Advanced: instruction table from a MAME set
    set_path: String,
    set_rec: Recognition,
    /// Apply the widescreen patch: off until the user ticks it, and off again whenever the source changes.
    set_widescreen: bool,
    /// Put in the Makoto fix: as the widescreen box.
    set_makoto: bool,
    set_rev: String,
    /// 0: from the chip names; k: GAMES[k - 1]
    set_game: usize,
    set_ultrabios: bool,
    set_images: bool,
    set_out: String,
    // Convert
    conv_image: String,
    conv_to_standard: bool,
    conv_entries: String,
    conv_code: String,
    conv_data: String,
    conv_out: String,
    // Check
    /// true: one bank of a pack; false: two program files
    check_from_pack: bool,
    check_standard: String,
    check_custom: String,
    check_pack: String,
    check_bank: usize,
    // Darksoft pack: bank to MAME set
    fd_pack: String,
    fd_bank: usize,
    /// 0: none (only the two program images); k: GAMES[k - 1]
    fd_game: usize,
    fd_variant: String,
    fd_out: String,
    // Darksoft pack: set or program into a bank
    td_source: String,
    td_rec: Recognition,
    /// Apply the widescreen patch: off until the user ticks it, and off again whenever the source changes.
    td_widescreen: bool,
    /// Put in the Makoto fix: as the widescreen box.
    td_makoto: bool,
    /// SIMM 1's sum byte: false as the SIMM check expects, true Darksoft's own byte.
    td_simm1_darksoft: bool,
    td_pack: String,
    td_bank: usize,
    /// 0: from the chip names; k: GAMES[k - 1]
    td_game: usize,
    td_rev: String,
    /// Darksoft's changes for his BIOS: on when the program starts.
    td_ultrabios: bool,
    /// The sum bytes for the test menu's SIMM check: on when the program starts.
    td_sums: bool,
    td_gfx: String,
    td_no_gfx: bool,
    td_variant: String,
    td_entries: String,
    td_code: String,
    td_data: String,
    /// Really write into the pack. Off unless the user ticks it, and off again after every run that wrote.
    td_write: bool,
    // Darksoft pack: copy a bank from another pack
    cb_source: String,
    /// 0 to 7: that bank; 8: all eight banks, each to its own number
    cb_bank: usize,
    cb_pack: String,
    /// 0: the same number; k: bank k - 1
    cb_to_bank: usize,
    cb_no_gfx: bool,
    /// Which SIMM 5 file of the source pack, and of the target pack (empty: as the source), when a pack has several.
    cb_variant: String,
    cb_to_variant: String,
    /// Really write into the target pack. Off unless the user ticks it, and off again after every run that wrote.
    cb_write: bool,
    // MAME / MiSTer: the widescreen game for MAME and MiSTer
    /// true: a bank of a Darksoft pack; false: a MAME set
    tm_from_pack: bool,
    tm_source: String,
    tm_rec: Recognition,
    tm_rev: String,
    /// 0: from the chip names; k: GAMES[k - 1]
    tm_game: usize,
    tm_pack: String,
    tm_info: PackInfo,
    tm_bank: usize,
    /// The SIMM 5 files of the pack (the text after "SIMM5_Final"), for the folder they were read from.
    tm_variants: (String, Vec<String>),
    /// 0: not named (the files must hold the same bytes for the bank); k: tm_variants.1[k - 1]
    tm_variant: usize,
    tm_bios: String,
    tm_out: String,
    tm_format: Format,
    /// Put in the Makoto fix (a set, or a bank of a pack it fits).
    tm_makoto: bool,
    // MAME / MiSTer: the test folder for MAME's key-0 machine
    km_image: String,
    km_table: String,
    km_bios: String,
    km_gfx: String,
    km_out: String,
    // Slots: a new pack, slot by slot
    sl_pack: String,
    sl_info: PackInfo,
    sl_sets: Vec<OwnSet>,
    /// The path typed into the field next to "Add".
    sl_add: String,
    sl_slots: [SlotChoice; 8],
    sl_wide: [bool; 8],
    /// Put in the Makoto fix, per slot.
    sl_makoto: [bool; 8],
    /// Darksoft's changes for his BIOS: on when the program starts.
    sl_ultrabios: bool,
    /// The sum bytes for the test menu's SIMM check: on when the program starts.
    sl_sums: bool,
    /// Correct Darksoft's Standard SH2 file of 2nd Impact: on when the program starts.
    sl_std_fix: bool,
    sl_out: String,
    sl_nos_on: bool,
    sl_nos: String,
    // cps3-nos: the files of a pack
    tn_pack: String,
    tn_out: String,
    // the job and its report
    log: String,
    rx: Option<mpsc::Receiver<Msg>>,
    started: Option<Instant>,
    show_about: bool,
}

/// The addresses or ranges of a hint field: one per line, or separated by spaces, commas or semicolons; spaces
/// around the dash of a range are allowed.
fn tokens(text: &str) -> Vec<String> {
    let mut t = text.replace(['\t', '\r'], " ");
    while t.contains(" -") || t.contains("- ") {
        t = t.replace(" -", "-").replace("- ", "-");
    }
    t.split(|c: char| c.is_whitespace() || c == ',' || c == ';').filter(|x| !x.is_empty()).map(str::to_string).collect()
}

/// The output folder to use: the one given, or the folder the input is in.
fn out_folder(given: &str, input: &str) -> String {
    let given = given.trim();
    if !given.is_empty() {
        return given.to_string();
    }
    match Path::new(input.trim()).parent() {
        Some(p) if !p.as_os_str().is_empty() => p.to_string_lossy().into_owned(),
        _ => ".".to_string(),
    }
}

fn dialog(title: &str, current: &str) -> rfd::FileDialog {
    let mut d = rfd::FileDialog::new().set_title(title);
    let cur = Path::new(current.trim());
    let dir = if cur.is_dir() { Some(cur) } else { cur.parent() };
    if let Some(dir) = dir
        && dir.is_dir()
    {
        d = d.set_directory(dir);
    }
    d
}

fn pick_file(title: &str, current: &mut String, filter: Option<(&str, &[&str])>) {
    let mut d = dialog(title, current);
    if let Some((name, exts)) = filter {
        d = d.add_filter(name, exts).add_filter("All files", &["*"]);
    }
    if let Some(p) = d.pick_file() {
        *current = p.to_string_lossy().into_owned();
    }
}

fn pick_folder(title: &str, current: &mut String) {
    if let Some(p) = dialog(title, current).pick_folder() {
        *current = p.to_string_lossy().into_owned();
    }
}

/// The least width of a column in the forms that are split in two, so that their labels line up.
const LABELS: f32 = 135.0;
/// The width of the path and text fields (the same in every form, so that split forms line up).
const FIELD: f32 = 520.0;

fn path_field(ui: &mut egui::Ui, value: &mut String, hint: &str) {
    ui.add(egui::TextEdit::singleline(value).hint_text(hint).desired_width(FIELD).min_size(egui::vec2(FIELD, 0.0)));
}

/// The line under a heading that says who a part is for and what it does.
fn who(ui: &mut egui::Ui, text: &str) {
    ui.label(egui::RichText::new(text).italics());
}

/// The trimmed text of a field, None when it is empty.
fn given(text: &str) -> Option<String> {
    let t = text.trim();
    if t.is_empty() { None } else { Some(t.to_string()) }
}

/// A game chooser; choice 0 is `none` ("from the chip names", "none"), choice k is GAMES[k - 1].
fn game_combo(ui: &mut egui::Ui, id: &str, value: &mut usize, none: &str) {
    let shown = |k: usize| match k {
        0 => none.to_string(),
        k => format!("{}  ({})", GAMES[k - 1].name, GAMES[k - 1].title),
    };
    egui::ComboBox::from_id_salt(id).width(360.0).selected_text(shown(*value)).show_ui(ui, |ui| {
        for k in 0..=GAMES.len() {
            ui.selectable_value(value, k, shown(k));
        }
    });
}

fn game_name(choice: usize) -> Option<String> {
    if choice == 0 { None } else { Some(GAMES[choice - 1].name.to_string()) }
}

/// A bank chooser, 0 to 7.
fn bank_combo(ui: &mut egui::Ui, id: &str, value: &mut usize) {
    egui::ComboBox::from_id_salt(id).width(60.0).selected_text(value.to_string()).show_ui(ui, |ui| {
        for k in 0..8usize {
            ui.selectable_value(value, k, k.to_string());
        }
    });
}

/// The three hint fields: entry addresses, code ranges, data ranges.
fn hint_fields(ui: &mut egui::Ui, entries: &mut String, code: &mut String, data: &mut String) {
    ui.label("Hints (optional; hex, one per line):");
    ui.columns(3, |cols| {
        let field = |ui: &mut egui::Ui, title: &str, hover: &str, hint: &str, value: &mut String| {
            ui.label(title).on_hover_text(hover);
            ui.add(
                egui::TextEdit::multiline(value)
                    .hint_text(hint)
                    .desired_rows(3)
                    .desired_width(f32::INFINITY)
                    .font(egui::TextStyle::Monospace),
            );
        };
        field(
            &mut cols[0],
            "Entry addresses",
            "An address that is code though nothing refers to it.",
            "0600F1B2",
            entries,
        );
        field(
            &mut cols[1],
            "Code ranges",
            "A range (inclusive) to take as instructions whatever the analysis says.",
            "0611C8C0-0611C8C7",
            code,
        );
        field(
            &mut cols[2],
            "Data ranges",
            "A range (inclusive) to take as data whatever the analysis says.",
            "06001660-06001660",
            data,
        );
    });
}

fn panic_text(p: Box<dyn std::any::Any + Send>) -> String {
    if let Some(s) = p.downcast_ref::<&str>() {
        s.to_string()
    } else if let Some(s) = p.downcast_ref::<String>() {
        s.clone()
    } else {
        "unknown".to_string()
    }
}

impl App {
    /// The window as it starts: in the Darksoft pack tab, Darksoft's changes and the sum bytes are on, as they
    /// are on the command line; writing into the pack is off.
    fn new() -> Self {
        App {
            td_ultrabios: true,
            td_sums: true,
            sl_ultrabios: true,
            sl_sums: true,
            sl_std_fix: true,
            check_from_pack: true,
            ..Default::default()
        }
    }

    fn running(&self) -> bool {
        self.rx.is_some()
    }

    /// Run a command on a background thread; its report lines come back over the channel.
    fn start(&mut self, job: Job, ctx: &egui::Context) {
        if self.running() {
            return;
        }
        let (tx, rx) = mpsc::channel::<Msg>();
        self.rx = Some(rx);
        self.started = Some(Instant::now());
        if !self.log.is_empty() {
            self.log.push('\n');
        }
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let line_tx = tx.clone();
            let line_ctx = ctx.clone();
            let mut log = move |line: &str| {
                let _ = line_tx.send(Msg::Line(line.to_string()));
                line_ctx.request_repaint();
            };
            // an error is a line in the report, and so is a fault in the program: the window never goes down
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| match &job {
                Job::Table(a) => cmd_table(a, &mut log),
                Job::Convert(a) => cmd_convert(a, &mut log),
                Job::Check(a) => cmd_check(a, &mut log),
                Job::FromDarksoft(a) => cmd_from_darksoft(a, &mut log),
                Job::ToDarksoft(a) => cmd_to_darksoft(a, &mut log),
                Job::CopyBank(a) => cmd_copy_bank(a, &mut log),
                Job::ToMame(a) => cmd_to_mame(a, &mut log),
                Job::Mame(a) => cmd_mame(a, &mut log),
                Job::Slots(a) => cmd_slots(a, &mut log),
                Job::ToNos(a) => cmd_to_nos(a, &mut log),
            }));
            let result = match result {
                Ok(r) => r,
                Err(p) => Err(format!("internal error: {}", panic_text(p))),
            };
            let _ = tx.send(Msg::Done(result));
            ctx.request_repaint();
        });
    }

    fn poll(&mut self) {
        let Some(rx) = &self.rx else { return };
        let mut done = false;
        loop {
            match rx.try_recv() {
                Ok(Msg::Line(line)) => {
                    self.log.push_str(&line);
                    self.log.push('\n');
                }
                Ok(Msg::Done(result)) => {
                    let secs = self.started.map(|t| t.elapsed().as_secs_f32()).unwrap_or(0.0);
                    match result {
                        Ok(()) => self.log.push_str(&format!("done in {secs:.1} s\n")),
                        Err(e) => self.log.push_str(&format!("ERROR: {e}\n")),
                    }
                    done = true;
                    break;
                }
                Err(mpsc::TryRecvError::Empty) => break,
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.log.push_str("ERROR: the job stopped without a result\n");
                    done = true;
                    break;
                }
            }
        }
        if done {
            self.rx = None;
            self.started = None;
        }
    }

    fn run_button(&self, ui: &mut egui::Ui, ready: bool, missing: &str) -> bool {
        self.run_button_named(ui, "Run", ready, missing)
    }

    fn run_button_named(&self, ui: &mut egui::Ui, label: &str, ready: bool, missing: &str) -> bool {
        let mut clicked = false;
        ui.horizontal(|ui| {
            let button = ui.add_enabled(ready && !self.running(), egui::Button::new(label));
            clicked = button.clicked();
            if self.running() {
                ui.spinner();
                let secs = self.started.map(|t| t.elapsed().as_secs()).unwrap_or(0);
                ui.label(format!("working ({secs} s); an image takes a few seconds"));
            } else if !ready {
                ui.weak(missing);
            }
        });
        clicked
    }

    fn tab_set(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let ultrabios = if self.set_ultrabios { Some(true) } else { None };
        let want = question(&self.set_path, &self.set_rev, self.set_game, ultrabios);
        let busy = self.running();
        if self.set_rec.update(want, busy, ctx) {
            self.set_widescreen = false;
            self.set_makoto = false;
        }
        ui.heading("Instruction table from a MAME set");
        who(
            ui,
            "For people who make or check Custom SH2 program files. The table says, part by part, which bytes of a \
             game's program are instructions; a security cart with key 0 (and Darksoft's Custom SH2 files) needs it. \
             Build a pack makes it on its own when it writes a game, so use this only to get the table itself, or the \
             two program files, from your MAME set of the game (a .zip such as sfiii3nr1.zip, or its folder).",
        );
        ui.add_space(6.0);
        egui::Grid::new("set_source").num_columns(3).min_col_width(LABELS).spacing([10.0, 6.0]).show(ui, |ui| {
            ui.label("Set (.zip or folder)");
            path_field(ui, &mut self.set_path, "sfiii3nr1.zip");
            ui.horizontal(|ui| {
                if ui.button("File…").clicked() {
                    pick_file("Choose a MAME set (.zip)", &mut self.set_path, Some(("MAME set (.zip)", &["zip"])));
                }
                if ui.button("Folder…").clicked() {
                    pick_folder("Choose the folder of a MAME set", &mut self.set_path);
                }
            });
            ui.end_row();
        });
        self.set_rec.show(ui, &self.set_path, &mut self.set_widescreen);
        self.set_rec.show_makoto(ui, &mut self.set_makoto);
        ui.add_space(4.0);
        egui::Grid::new("set").num_columns(3).min_col_width(LABELS).spacing([10.0, 6.0]).show(ui, |ui| {
            ui.label("Revision");
            ui.add(
                egui::TextEdit::singleline(&mut self.set_rev)
                    .hint_text("only when the set holds several, e.g. 990608")
                    .desired_width(FIELD)
                    .min_size(egui::vec2(FIELD, 0.0)),
            );
            ui.label("");
            ui.end_row();

            ui.label("Game");
            game_combo(ui, "game", &mut self.set_game, "from the chip names");
            ui.label("");
            ui.end_row();

            ui.label("Output folder");
            path_field(ui, &mut self.set_out, "empty: the folder the set is in");
            if ui.button("Folder…").clicked() {
                pick_folder("Choose the output folder", &mut self.set_out);
            }
            ui.end_row();
        });
        ui.add_space(4.0);
        ui.checkbox(&mut self.set_ultrabios, "Darksoft's changes for his BIOS").on_hover_text(
            "Makes, before the table is built, the changes Darksoft makes to a game for his UltraSIMM kit: the region \
             from the RAM byte his BIOS menu sets, the cart ID CAP-33S-1, and Red Earth's CD check taken out.",
        );
        ui.checkbox(&mut self.set_images, "also write program images")
            .on_hover_text("<name>-standard.bin and <name>-custom.bin. They hold game data: keep them to yourself.");
        ui.add_space(8.0);
        let ready = !self.set_path.trim().is_empty();
        if self.run_button(ui, ready, "choose a set first") {
            let rev = self.set_rev.trim();
            let job = Job::Table(TableArgs {
                set: self.set_path.trim().to_string(),
                game: game_name(self.set_game),
                rev: given(rev),
                out: out_folder(&self.set_out, &self.set_path),
                images: self.set_images,
                ultrabios: self.set_ultrabios,
                widescreen: self.set_widescreen,
                makoto_fix: self.set_makoto,
                patches: None,
                entry: Vec::new(),
                code: Vec::new(),
                data: Vec::new(),
            });
            self.start(job, ctx);
        }
    }

    fn tab_convert(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.heading("Convert a program file");
        who(
            ui,
            "For a program of your own, a patched game or homebrew, as one program file: the program as the CPU sees \
             it, 8 or 16 MB (not a MAME set; \"also write program images\" and \"Take a bank apart\" write such files). \
             Standard to Custom makes the version for a security cart with key 0; Custom to Standard goes back.",
        );
        ui.add_space(6.0);
        egui::Grid::new("convert").num_columns(3).spacing([10.0, 6.0]).show(ui, |ui| {
            ui.label("Image");
            path_field(ui, &mut self.conv_image, "one program file, 8 or 16 MB");
            if ui.button("File…").clicked() {
                pick_file("Choose a raw program image", &mut self.conv_image, Some(("Program image (.bin)", &["bin"])));
            }
            ui.end_row();

            ui.label("Direction");
            ui.horizontal(|ui| {
                ui.radio_value(&mut self.conv_to_standard, false, "Standard to Custom")
                    .on_hover_text("The image is a plain program; writes <name>-custom.bin and the table.");
                ui.radio_value(&mut self.conv_to_standard, true, "Custom to Standard")
                    .on_hover_text("The image is in key-0 form; writes <name>-standard.bin and the table.");
            });
            ui.label("");
            ui.end_row();

            ui.label("Output folder");
            path_field(ui, &mut self.conv_out, "empty: the folder the image is in");
            if ui.button("Folder…").clicked() {
                pick_folder("Choose the output folder", &mut self.conv_out);
            }
            ui.end_row();
        });
        ui.add_space(6.0);
        hint_fields(ui, &mut self.conv_entries, &mut self.conv_code, &mut self.conv_data);
        ui.add_space(8.0);
        let ready = !self.conv_image.trim().is_empty();
        if self.run_button(ui, ready, "choose an image first") {
            let job = Job::Convert(ConvertArgs {
                image: self.conv_image.trim().to_string(),
                to_custom: !self.conv_to_standard,
                out: out_folder(&self.conv_out, &self.conv_image),
                name: None,
                entry: tokens(&self.conv_entries),
                code: tokens(&self.conv_code),
                data: tokens(&self.conv_data),
            });
            self.start(job, ctx);
        }
    }

    fn tab_check(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.heading("Check a Custom SH2 program");
        who(
            ui,
            "For checking someone's table, such as Darksoft's. Compares a Custom SH2 program with its Standard SH2 twin \
             and lists the instructions the Custom one stores plain (a security cart would run garbage there) and what \
             it stores encrypted that is not an instruction. Nothing is written.",
        );
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.label("Compare");
            ui.radio_value(&mut self.check_from_pack, true, "one bank of a Darksoft pack (both of its program files)");
            ui.radio_value(&mut self.check_from_pack, false, "two program files");
        });
        ui.add_space(4.0);
        if self.check_from_pack {
            egui::Grid::new("check_pack").num_columns(3).min_col_width(LABELS).spacing([10.0, 6.0]).show(ui, |ui| {
                ui.label("Pack folder");
                path_field(ui, &mut self.check_pack, "the folder that holds \"SIMM 1-2\" and \"SIMM 3-6\"");
                if ui.button("Folder…").clicked() {
                    pick_folder("Choose the pack folder", &mut self.check_pack);
                }
                ui.end_row();

                ui.label("Bank");
                bank_combo(ui, "check_bank", &mut self.check_bank);
                ui.label("");
                ui.end_row();
            });
        } else {
            egui::Grid::new("check").num_columns(3).min_col_width(LABELS).spacing([10.0, 6.0]).show(ui, |ui| {
                ui.label("Standard program");
                path_field(ui, &mut self.check_standard, "the plain program, one 8 or 16 MB file");
                if ui.button("File…").clicked() {
                    pick_file(
                        "Choose the Standard program file",
                        &mut self.check_standard,
                        Some(("Program image (.bin)", &["bin"])),
                    );
                }
                ui.end_row();

                ui.label("Custom program");
                path_field(ui, &mut self.check_custom, "the same program in key-0 form, the same size");
                if ui.button("File…").clicked() {
                    pick_file(
                        "Choose the Custom program file",
                        &mut self.check_custom,
                        Some(("Program image (.bin)", &["bin"])),
                    );
                }
                ui.end_row();
            });
            ui.weak(
                "A file of a Darksoft pack is not one program: each holds half of every word of eight games. For a \
                 pack, choose \"one bank of a Darksoft pack\" above.",
            );
        }
        ui.add_space(8.0);
        let (ready, missing) = if self.check_from_pack {
            (!self.check_pack.trim().is_empty(), "choose the pack folder first")
        } else {
            (!self.check_standard.trim().is_empty() && !self.check_custom.trim().is_empty(), "choose both files first")
        };
        if self.run_button(ui, ready, missing) {
            let job = Job::Check(if self.check_from_pack {
                CheckArgs {
                    pack: Some(self.check_pack.trim().to_string()),
                    bank: Some(self.check_bank as i64),
                    ..Default::default()
                }
            } else {
                CheckArgs {
                    images: vec![self.check_standard.trim().to_string(), self.check_custom.trim().to_string()],
                    ..Default::default()
                }
            });
            self.start(job, ctx);
        }
    }
}

impl App {
    fn tab_apart(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.heading("Take a bank apart");
        who(
            ui,
            "For looking inside a pack. Writes one bank's two program files (bank<N>-standard.bin and \
             bank<N>-custom.bin) and, with a game chosen, a folder of MAME chips as the bank has them, Darksoft's \
             changes and all. For the widescreen game in MAME, use the MAME / MiSTer tab instead. Only reads the pack.",
        );
        ui.add_space(4.0);
        egui::Grid::new("fd").num_columns(3).min_col_width(LABELS).spacing([10.0, 6.0]).show(ui, |ui| {
            ui.label("Pack folder");
            path_field(ui, &mut self.fd_pack, "the folder that holds \"SIMM 1-2\" and \"SIMM 3-6\"");
            if ui.button("Folder…").clicked() {
                pick_folder("Choose the pack folder", &mut self.fd_pack);
            }
            ui.end_row();

            ui.label("Bank");
            bank_combo(ui, "fd_bank", &mut self.fd_bank);
            ui.label("");
            ui.end_row();

            ui.label("Game");
            game_combo(ui, "fd_game", &mut self.fd_game, "none (only the two program images)");
            ui.label("");
            ui.end_row();

            ui.label("SIMM 5 variant");
            ui.add(
                egui::TextEdit::singleline(&mut self.fd_variant)
                    .hint_text("only when the pack has several SIMM 5 files, e.g. _MakotoFIX")
                    .desired_width(FIELD)
                    .min_size(egui::vec2(FIELD, 0.0)),
            );
            ui.label("");
            ui.end_row();

            ui.label("Output folder");
            path_field(ui, &mut self.fd_out, "where the images and the chips go");
            if ui.button("Folder…").clicked() {
                pick_folder("Choose the output folder", &mut self.fd_out);
            }
            ui.end_row();
        });
        ui.add_space(6.0);
        let ready = !self.fd_pack.trim().is_empty() && !self.fd_out.trim().is_empty();
        if self.run_button(ui, ready, "choose the pack folder and an output folder first") {
            let job = Job::FromDarksoft(FromDarksoftArgs {
                pack: self.fd_pack.trim().to_string(),
                bank: self.fd_bank as i64,
                game: game_name(self.fd_game),
                gfx_variant: given(&self.fd_variant),
                out: self.fd_out.trim().to_string(),
            });
            self.start(job, ctx);
        }
    }

    fn tab_pack_edit(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let want = question(&self.td_source, &self.td_rev, self.td_game, Some(self.td_ultrabios));
        let busy = self.running();
        if self.td_rec.update(want, busy, ctx) {
            self.td_widescreen = false;
            self.td_makoto = false;
        }
        who(
            ui,
            "Build a pack does these jobs too, and safely: it writes a new pack folder. The two parts here change the \
             files of a pack you already have, in place, and have a few more options (graphics from another set, the \
             SIMM 5 file, SIMM 1's sum byte, hints). Work on a copy of your pack.",
        );
        ui.add_space(8.0);
        ui.heading("Set or program into a bank");
        ui.label(
            "Puts an official set, or a plain program of your own, into one bank of a pack: the Standard SH2 program, \
             the Custom SH2 program and, from a set, the graphics chips.",
        );
        ui.label(
            egui::RichText::new(
                "This changes the pack's files in place. Work on a copy of your pack, never on your only one. With the \
                 box at the bottom unticked the run is a dry run: everything is read and analyzed, nothing is written.",
            )
            .strong(),
        );
        ui.add_space(4.0);
        egui::Grid::new("td_source").num_columns(3).min_col_width(LABELS).spacing([10.0, 6.0]).show(ui, |ui| {
            ui.label("Source");
            path_field(ui, &mut self.td_source, "a MAME set (.zip or folder) or a plain program image");
            ui.horizontal(|ui| {
                if ui.button("File…").clicked() {
                    pick_file("Choose a MAME set (.zip) or a plain program image", &mut self.td_source, None);
                }
                if ui.button("Folder…").clicked() {
                    pick_folder("Choose the folder of a MAME set", &mut self.td_source);
                }
            });
            ui.end_row();
        });
        self.td_rec.show(ui, &self.td_source, &mut self.td_widescreen);
        self.td_rec.show_makoto(ui, &mut self.td_makoto);
        ui.add_space(4.0);
        egui::Grid::new("td").num_columns(3).min_col_width(LABELS).spacing([10.0, 6.0]).show(ui, |ui| {
            ui.label("Pack folder (a copy)");
            path_field(ui, &mut self.td_pack, "a COPY of the folder that holds \"SIMM 1-2\" and \"SIMM 3-6\"");
            if ui.button("Folder…").clicked() {
                pick_folder("Choose the pack folder (a copy of your pack)", &mut self.td_pack);
            }
            ui.end_row();

            ui.label("Bank");
            bank_combo(ui, "td_bank", &mut self.td_bank);
            ui.label("");
            ui.end_row();

            ui.label("Game");
            game_combo(ui, "td_game", &mut self.td_game, "from the chip names");
            ui.label("");
            ui.end_row();

            ui.label("Revision");
            ui.add(
                egui::TextEdit::singleline(&mut self.td_rev)
                    .hint_text("only when the set holds several, e.g. 990608")
                    .desired_width(FIELD)
                    .min_size(egui::vec2(FIELD, 0.0)),
            );
            ui.label("");
            ui.end_row();

            ui.label("Graphics set");
            path_field(ui, &mut self.td_gfx, "empty: the graphics chips of the source set");
            ui.horizontal(|ui| {
                if ui.button("File…").clicked() {
                    pick_file(
                        "Choose a MAME set (.zip) with the graphics chips",
                        &mut self.td_gfx,
                        Some(("MAME set (.zip)", &["zip"])),
                    );
                }
                if ui.button("Folder…").clicked() {
                    pick_folder("Choose the folder of a MAME set with the graphics chips", &mut self.td_gfx);
                }
            });
            ui.end_row();

            ui.label("SIMM 5 variant");
            ui.add(
                egui::TextEdit::singleline(&mut self.td_variant)
                    .hint_text("only when the pack has several SIMM 5 files, e.g. _MakotoFIX")
                    .desired_width(FIELD)
                    .min_size(egui::vec2(FIELD, 0.0)),
            );
            ui.label("");
            ui.end_row();
        });
        ui.add_space(4.0);
        ui.checkbox(
            &mut self.td_ultrabios,
            "Darksoft's changes for his BIOS (region from his menu, cart ID, Red Earth's CD check)",
        )
        .on_hover_text("On unless you untick it: the program is changed the way Darksoft changes a game for his kit.");
        ui.checkbox(&mut self.td_sums, "sum bytes for the test menu's SIMM check").on_hover_text(
            "On unless you untick it: one byte per SIMM is set so that the byte sums fit the table in the BIOS \
             (067FEE07 and 06FFEE07 in the program, 1FF703 of the last chip of a graphics SIMM).",
        );
        ui.horizontal(|ui| {
            ui.add_space(18.0);
            ui.add_enabled_ui(self.td_sums, |ui| {
                ui.label("SIMM 1's sum byte:");
                ui.radio_value(&mut self.td_simm1_darksoft, false, "as the SIMM check expects")
                    .on_hover_text("SIMM 1's byte sum is brought to the value the table in the BIOS has for it.");
                ui.radio_value(&mut self.td_simm1_darksoft, true, "Darksoft's own byte").on_hover_text(
                    "The byte he has there when the program is one of his own, for a file that is his byte for byte; \
                     left alone when it is not. The SIMM check then shows SIMM 1 as NG, as it does with his files.",
                );
            });
        });
        ui.checkbox(&mut self.td_no_gfx, "leave the bank's graphics as they are");
        ui.add_space(6.0);
        hint_fields(ui, &mut self.td_entries, &mut self.td_code, &mut self.td_data);
        ui.add_space(8.0);
        ui.checkbox(&mut self.td_write, "really write into the pack (it must be a copy)").on_hover_text(
            "Unticked: a dry run that writes nothing. The box is cleared again after every run that wrote.",
        );
        ui.add_space(4.0);
        let ready = !self.td_source.trim().is_empty() && !self.td_pack.trim().is_empty();
        let label = if self.td_write { "Run and write into the pack" } else { "Run (dry run, nothing is written)" };
        if self.run_button_named(ui, label, ready, "choose a source and the pack folder first") {
            let job = Job::ToDarksoft(ToDarksoftArgs {
                source: self.td_source.trim().to_string(),
                image: None,
                key0: false,
                pack: self.td_pack.trim().to_string(),
                bank: self.td_bank as i64,
                game: game_name(self.td_game),
                rev: given(&self.td_rev),
                ultrabios: Some(self.td_ultrabios),
                sums: self.td_sums,
                simm1_darksoft: self.td_simm1_darksoft,
                widescreen: self.td_widescreen,
                makoto_fix: self.td_makoto,
                patches: None,
                gfx: given(&self.td_gfx),
                no_gfx: self.td_no_gfx,
                gfx_variant: given(&self.td_variant),
                write: self.td_write,
                entry: tokens(&self.td_entries),
                code: tokens(&self.td_code),
                data: tokens(&self.td_data),
            });
            // every run that writes needs the box ticked anew
            self.td_write = false;
            self.start(job, ctx);
        }

        ui.add_space(10.0);
        ui.separator();
        ui.add_space(6.0);
        ui.heading("Copy a bank from another pack");
        ui.label(
            "Copies one bank of a pack into a bank of another pack as it is: the Standard SH2 program, the Custom SH2 \
             program and the graphics, byte for byte. With your untouched original pack as the source it puts \
             Darksoft's own version of a game back into a pack you have changed. The source pack is only read.",
        );
        ui.label(
            egui::RichText::new(
                "This changes the target pack's files in place: the target must be a copy. With the box below unticked \
                 the run is a dry run that says how much differs and writes nothing.",
            )
            .strong(),
        );
        ui.add_space(4.0);
        egui::Grid::new("cb").num_columns(3).min_col_width(LABELS).spacing([10.0, 6.0]).show(ui, |ui| {
            ui.label("Source pack folder");
            path_field(ui, &mut self.cb_source, "the pack to take the bank from (your untouched original, say)");
            if ui.button("Folder…").clicked() {
                pick_folder("Choose the pack to take the bank from", &mut self.cb_source);
            }
            ui.end_row();

            ui.label("Bank");
            let bank = |k: usize| if k == 8 { "all eight banks".to_string() } else { k.to_string() };
            egui::ComboBox::from_id_salt("cb_bank").width(140.0).selected_text(bank(self.cb_bank)).show_ui(ui, |ui| {
                for k in 0..=8usize {
                    ui.selectable_value(&mut self.cb_bank, k, bank(k));
                }
            });
            ui.label("");
            ui.end_row();

            ui.label("Target pack (a copy)");
            path_field(ui, &mut self.cb_pack, "the pack to write into: a COPY");
            if ui.button("Folder…").clicked() {
                pick_folder("Choose the pack to write into (a copy of your pack)", &mut self.cb_pack);
            }
            ui.end_row();

            if self.cb_bank < 8 {
                ui.label("Target bank");
                let shown = |k: usize| if k == 0 { "the same number".to_string() } else { (k - 1).to_string() };
                egui::ComboBox::from_id_salt("cb_to_bank").width(140.0).selected_text(shown(self.cb_to_bank)).show_ui(
                    ui,
                    |ui| {
                        for k in 0..=8usize {
                            ui.selectable_value(&mut self.cb_to_bank, k, shown(k));
                        }
                    },
                );
                ui.label("");
                ui.end_row();
            }

            ui.label("SIMM 5 variant");
            ui.add(
                egui::TextEdit::singleline(&mut self.cb_variant)
                    .hint_text("only when the source pack has several SIMM 5 files, e.g. _MakotoFIX")
                    .desired_width(FIELD)
                    .min_size(egui::vec2(FIELD, 0.0)),
            );
            ui.label("");
            ui.end_row();

            ui.label("Target's SIMM 5 variant");
            ui.add(
                egui::TextEdit::singleline(&mut self.cb_to_variant)
                    .hint_text("empty: the same as the source's")
                    .desired_width(FIELD)
                    .min_size(egui::vec2(FIELD, 0.0)),
            );
            ui.label("");
            ui.end_row();
        });
        if self.cb_bank == 8 {
            ui.weak("Every bank goes to its own number: the target pack becomes a copy of the source pack.");
        }
        ui.add_space(4.0);
        ui.checkbox(&mut self.cb_no_gfx, "copy the two program files only (leave the target's graphics as they are)");
        ui.checkbox(&mut self.cb_write, "really write into the target pack (it must be a copy)").on_hover_text(
            "Unticked: a dry run that writes nothing. The box is cleared again after every run that wrote.",
        );
        ui.add_space(4.0);
        let ready = !self.cb_source.trim().is_empty() && !self.cb_pack.trim().is_empty();
        let label =
            if self.cb_write { "Copy the bank into the target pack" } else { "Run (dry run, nothing is written)" };
        if self.run_button_named(ui, label, ready, "choose the source pack and the target pack first") {
            let job = Job::CopyBank(CopyBankArgs {
                source: self.cb_source.trim().to_string(),
                pack: self.cb_pack.trim().to_string(),
                bank: if self.cb_bank == 8 { "all".to_string() } else { self.cb_bank.to_string() },
                to_bank: if self.cb_bank == 8 || self.cb_to_bank == 0 {
                    None
                } else {
                    Some(self.cb_to_bank as i64 - 1)
                },
                no_gfx: self.cb_no_gfx,
                gfx_variant: given(&self.cb_variant),
                to_gfx_variant: given(&self.cb_to_variant),
                write: self.cb_write,
            });
            self.cb_write = false;
            self.start(job, ctx);
        }
    }
}

impl App {
    /// The folder of the Slots tab's pack field, when it is a folder that is there.
    fn slots_pack(&self) -> Option<String> {
        given(&self.sl_pack).filter(|p| Path::new(p).is_dir())
    }

    /// Whether a widescreen patch fits what slot `n` is to get: "as the pack has it" is the pack's own bank `n`
    /// (nothing without a pack).
    fn slot_fits(&self, n: usize, choice: &SlotChoice) -> bool {
        let bank = |k: usize| self.sl_info.current() && self.sl_info.banks.get(k).is_some_and(|b| b.1);
        match choice {
            SlotChoice::Keep => self.slots_pack().is_some() && bank(n),
            SlotChoice::Bank(k) => bank(*k),
            SlotChoice::Set(path) => self.sl_sets.iter().any(|s| s.path == *path && s.rec.current() && s.rec.fits),
        }
    }

    /// Whether the Makoto fix fits what slot `n` is to get (a set as it is once Darksoft's changes are made, when
    /// they are ticked: they put the fix in themselves).
    fn slot_makoto_fits(&self, n: usize, choice: &SlotChoice) -> bool {
        let bank = |k: usize| self.sl_info.current() && self.sl_info.banks.get(k).is_some_and(|b| b.2 == Makoto::Fits);
        match choice {
            SlotChoice::Keep => self.slots_pack().is_some() && bank(n),
            SlotChoice::Bank(k) => bank(*k),
            SlotChoice::Set(path) => {
                self.sl_sets.iter().any(|s| s.path == *path && s.rec.current() && s.rec.makoto == Some(Makoto::Fits))
            }
        }
    }

    /// The arguments of `slots` for what the tab holds.
    fn slots_args(&self, write: bool) -> SlotsArgs {
        let mut slot = Vec::new();
        let mut wide = Vec::new();
        let mut fix = Vec::new();
        let mut rev = Vec::new();
        for (n, choice) in self.sl_slots.iter().enumerate() {
            // "as the pack has it" with widescreen or the Makoto fix: --widescreen N or --makoto-fix N alone, which
            // changes the pack's own bank N
            match choice {
                SlotChoice::Keep if !(self.sl_wide[n] || self.sl_makoto[n]) || given(&self.sl_pack).is_none() => {
                    continue;
                }
                SlotChoice::Keep => {}
                SlotChoice::Bank(k) => slot.push(format!("{n}=bank:{k}")),
                SlotChoice::Set(path) => {
                    slot.push(format!("{n}={path}"));
                    // the revision picked for a merged set, for each slot that uses it
                    if let Some(r) = self.sl_sets.iter().find(|s| s.path == *path).and_then(OwnSet::rev_text) {
                        rev.push(format!("{n}={r}"));
                    }
                }
            }
            if self.sl_wide[n] {
                wide.push(n.to_string());
            }
            if self.sl_makoto[n] {
                fix.push(n.to_string());
            }
        }
        SlotsArgs {
            out: self.sl_out.trim().to_string(),
            pack: given(&self.sl_pack),
            slot,
            rev,
            widescreen: if wide.is_empty() { None } else { Some(wide.join(",")) },
            makoto_fix: if fix.is_empty() { None } else { Some(fix.join(",")) },
            ultrabios: self.sl_ultrabios,
            sums: self.sl_sums,
            standard_fix: self.sl_std_fix,
            nos: if self.sl_nos_on { given(&self.sl_nos) } else { None },
            write,
            ..Default::default()
        }
    }

    /// Add a set to the list of the Slots tab (once).
    fn add_set(&mut self, path: &str) {
        let path = path.trim();
        if !path.is_empty() && !self.sl_sets.iter().any(|s| s.path == path) {
            let revs = set_revisions(path);
            self.sl_sets.push(OwnSet { path: path.to_string(), revs, ..Default::default() });
        }
    }

    fn tab_slots(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        // what the pack holds and what the sets are: looked at one after the other, and not while a job runs
        let busy = self.running();
        let pack = self.slots_pack();
        self.sl_info.update(pack.clone(), busy, ctx);
        let mut looking = busy || self.sl_info.rx.is_some();
        let ultrabios = Some(self.sl_ultrabios);
        for set in &mut self.sl_sets {
            // a merged set is looked at once a revision is picked
            let want = if set.revs.is_empty() || set.rev.is_some() {
                question(&set.path, &set.rev_text().unwrap_or_default(), 0, ultrabios)
            } else {
                None
            };
            set.rec.update(want, looking, ctx);
            looking = looking || set.rec.rx.is_some();
        }
        // a choice that is no longer there goes back to the first one
        let banks = if self.sl_info.current() { self.sl_info.banks.len() } else { 0 };
        for n in 0..8 {
            let gone = match &self.sl_slots[n] {
                SlotChoice::Keep => false,
                SlotChoice::Bank(k) => pack.is_none() || (self.sl_info.current() && *k >= banks),
                SlotChoice::Set(path) => !self.sl_sets.iter().any(|s| s.path == *path),
            };
            if gone {
                self.sl_slots[n] = SlotChoice::Keep;
            }
            if self.sl_wide[n] && !self.slot_fits(n, &self.sl_slots[n]) {
                let waiting = match &self.sl_slots[n] {
                    SlotChoice::Keep | SlotChoice::Bank(_) => pack.is_some() && !self.sl_info.current(),
                    SlotChoice::Set(path) => self.sl_sets.iter().any(|s| s.path == *path && !s.rec.current()),
                };
                if !waiting {
                    self.sl_wide[n] = false;
                }
            }
            if self.sl_makoto[n] && !self.slot_makoto_fits(n, &self.sl_slots[n]) {
                let waiting = match &self.sl_slots[n] {
                    SlotChoice::Keep | SlotChoice::Bank(_) => pack.is_some() && !self.sl_info.current(),
                    SlotChoice::Set(path) => self.sl_sets.iter().any(|s| s.path == *path && !s.rec.current()),
                };
                if !waiting {
                    self.sl_makoto[n] = false;
                }
            }
        }

        ui.heading("Build a pack for the Darksoft UltraSIMM kit");
        ui.label(
            "Makes a NEW pack folder with the game of your choice in each of the eight slots (banks): games from the \
             pack you start from, or from your MAME sets, each with the widescreen patch where one fits. A game works \
             in any slot. Nothing is overwritten: the pack you start from is only read, and the new folder must be new \
             or empty. A Darksoft pack is the folder that holds \"SIMM 1-2\" and \"SIMM 3-6\".",
        );
        ui.add_space(4.0);
        egui::Grid::new("sl_pack").num_columns(3).min_col_width(LABELS).spacing([10.0, 6.0]).show(ui, |ui| {
            ui.label("Pack to start from (only read)");
            path_field(ui, &mut self.sl_pack, "empty: no pack, and slots that are not filled stay empty");
            if ui.button("Choose…").clicked() {
                pick_folder("Choose the pack to start from (it is only read)", &mut self.sl_pack);
            }
            ui.end_row();
        });
        if given(&self.sl_pack).is_none() {
            ui.weak("Without a pack, the new pack starts as eight empty banks.");
        } else if pack.is_none() {
            ui.weak("No such folder.");
        } else if !self.sl_info.current() {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.weak("looking at the pack");
            });
        } else if let Some(e) = &self.sl_info.error {
            ui.label(e);
        } else {
            ui.weak("The pack's banks are in the lists below.");
        }

        ui.add_space(8.0);
        ui.strong("Your own sets");
        let mut remove: Option<usize> = None;
        egui::Grid::new("sl_sets").num_columns(2).spacing([10.0, 4.0]).show(ui, |ui| {
            for (k, set) in self.sl_sets.iter_mut().enumerate() {
                if ui.button("Remove").clicked() {
                    remove = Some(k);
                }
                ui.vertical(|ui| {
                    ui.label(format!("{}: {}", set.name(), set.what()));
                    if !set.revs.is_empty() {
                        ui.horizontal(|ui| {
                            ui.label("revision:");
                            let shown = set.rev.as_deref().map(revision_label).unwrap_or("choose one").to_string();
                            egui::ComboBox::from_id_salt(("sl_rev", k)).selected_text(shown).show_ui(ui, |ui| {
                                for r in &set.revs {
                                    ui.selectable_value(&mut set.rev, Some(r.clone()), revision_label(r));
                                }
                            });
                        });
                    }
                    if let Some(line) = set.patch_line() {
                        ui.weak(line);
                    }
                });
                ui.end_row();
            }
        });
        if let Some(k) = remove {
            self.sl_sets.remove(k);
        }
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.sl_add)
                    .hint_text("a set (.zip or folder), a plain program image or a UniCD game folder")
                    .desired_width(FIELD)
                    .min_size(egui::vec2(FIELD, 0.0)),
            );
            if ui.add_enabled(!self.sl_add.trim().is_empty(), egui::Button::new("Add")).clicked() {
                let path = std::mem::take(&mut self.sl_add);
                self.add_set(&path);
            }
            if ui.button("Add a set…").clicked() {
                let mut path = String::new();
                pick_file("Choose a MAME set (.zip) or a plain program image", &mut path, None);
                self.add_set(&path);
            }
            if ui
                .button("Add a folder…")
                .on_hover_text(
                    "A MAME set as a folder, or a game folder of one of Darksoft's \"standard SH2\" UniCD images \
                     (NG, WZ, JO, JB, S1, S2 in the unpacked image; 2nd Impact is the image's own top folder).",
                )
                .clicked()
            {
                let mut path = String::new();
                pick_folder("Choose a set folder or a UniCD game folder", &mut path);
                self.add_set(&path);
            }
        });

        ui.add_space(8.0);
        ui.strong("What goes into each slot");
        // the entries of every list: the first one, the banks of the pack, the sets
        let mut entries: Vec<(SlotChoice, String)> =
            vec![(SlotChoice::Keep, if pack.is_some() { "as the pack has it" } else { "empty" }.to_string())];
        if self.sl_info.current() {
            // the line of pack-list
            for (k, (text, fits, _)) in self.sl_info.banks.iter().enumerate() {
                let fits = if *fits { "; a widescreen patch fits" } else { "" };
                entries.push((SlotChoice::Bank(k), format!("bank {k}: {text}{fits}")));
            }
        }
        for set in &self.sl_sets {
            entries.push((SlotChoice::Set(set.path.clone()), format!("{}: {}", set.name(), set.what())));
        }
        let fits: Vec<bool> = (0..8).map(|n| self.slot_fits(n, &self.sl_slots[n])).collect();
        let fix_fits: Vec<bool> = (0..8).map(|n| self.slot_makoto_fits(n, &self.sl_slots[n])).collect();
        egui::Grid::new("sl_slots").num_columns(4).spacing([10.0, 6.0]).show(ui, |ui| {
            for n in 0..8 {
                ui.label(format!("Slot {n}"));
                let shown = entries
                    .iter()
                    .find(|(c, _)| *c == self.sl_slots[n])
                    .map(|(_, text)| text.clone())
                    .unwrap_or_else(|| "looking at the pack".to_string());
                egui::ComboBox::from_id_salt(("sl_slot", n))
                    .width(FIELD + 110.0)
                    .height(420.0)
                    // A long bank name must not widen the box: that pushes the two columns of boxes off the window.
                    .truncate()
                    .selected_text(shown.clone())
                    .show_ui(ui, |ui| {
                        for (choice, text) in &entries {
                            ui.selectable_value(&mut self.sl_slots[n], choice.clone(), text);
                        }
                    })
                    .response
                    .on_hover_text(shown);
                ui.add_enabled(fits[n], egui::Checkbox::new(&mut self.sl_wide[n], "widescreen")).on_disabled_hover_text(
                    "Only when a widescreen patch fits what this slot gets: a bank of the pack that the list says a \
                     patch fits (for \"as the pack has it\", the pack's own bank of this slot), or a set a patch fits.",
                );
                ui.add_enabled(fix_fits[n], egui::Checkbox::new(&mut self.sl_makoto[n], "Makoto fix"))
                    .on_hover_text(MAKOTO_HOVER)
                    .on_disabled_hover_text(
                        "Only for 3rd Strike 990512 without the fix. Darksoft's bank 5 has it, and his changes for his \
                         BIOS put it into a 990512 set of yours.",
                    );
                ui.end_row();
            }
        });

        ui.add_space(6.0);
        ui.checkbox(
            &mut self.sl_ultrabios,
            "Darksoft's changes for his BIOS (region from his menu, cart ID, Red Earth's CD check)",
        )
        .on_hover_text("For the sets and images written. On unless you untick it.");
        ui.checkbox(&mut self.sl_sums, "sum bytes for the test menu's SIMM check")
            .on_hover_text("For the sets and images written. On unless you untick it.");
        ui.checkbox(&mut self.sl_std_fix, "correct Darksoft's Standard SH2 file of 2nd Impact").on_hover_text(
            "His Standard SH2 file of 2nd Impact still holds 348 instruction halfwords encrypted. With this on, every \
             slot of the new pack that holds that file gets the Standard program made anew from the bank's Custom \
             program, which is the official program. On unless you untick it.",
        );
        ui.add_space(4.0);
        egui::Grid::new("sl_out").num_columns(3).min_col_width(LABELS).spacing([10.0, 6.0]).show(ui, |ui| {
            ui.label("New pack folder");
            path_field(ui, &mut self.sl_out, "a new or empty folder: the pack is made there");
            if ui.button("Choose…").clicked() {
                pick_folder("Choose a new or empty folder for the new pack", &mut self.sl_out);
            }
            ui.end_row();
        });
        ui.horizontal(|ui| {
            ui.checkbox(&mut self.sl_nos_on, "also write the cps3-nos files (NOS10 to NOS60) into");
            ui.add_enabled(
                self.sl_nos_on,
                egui::TextEdit::singleline(&mut self.sl_nos)
                    .hint_text("a folder for the NOS files")
                    .desired_width(360.0),
            );
            if ui.add_enabled(self.sl_nos_on, egui::Button::new("Choose…")).clicked() {
                pick_folder("Choose a folder for the cps3-nos files", &mut self.sl_nos);
            }
        });
        ui.add_space(6.0);
        let ready = !self.sl_out.trim().is_empty() && !busy;
        let mut run: Option<bool> = None;
        ui.horizontal(|ui| {
            if ui.add_enabled(ready, egui::Button::new("Show the plan")).clicked() {
                run = Some(false);
            }
            if ui.add_enabled(ready, egui::Button::new("Make the pack")).clicked() {
                run = Some(true);
            }
            if busy {
                ui.spinner();
                let secs = self.started.map(|t| t.elapsed().as_secs()).unwrap_or(0);
                ui.label(format!("working ({secs} s); copying a pack and writing a game take a while"));
            } else if self.sl_out.trim().is_empty() {
                ui.weak("choose the new pack folder first");
            }
        });
        if let Some(write) = run {
            let job = Job::Slots(self.slots_args(write));
            self.start(job, ctx);
        }
    }

    fn tab_nos(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.heading("cps3-nos files from a pack");
        ui.label(
            "Writes the files of a cps3-nos kit (NOS10 to NOS60) from a Darksoft pack: the same eight games in the same \
             order, in that kit's byte order. The program SIMMs come out twice, as _Standard and as _Custom; write the \
             pair that fits the CPU of the cartridge. The pack is only read, and nothing is overwritten. The files \
             were checked against that project's own converter; they have not been run on such a kit.",
        );
        ui.weak(
            "Build a pack can write these files too, for the new pack it makes (\"also write the cps3-nos files\").",
        );
        ui.add_space(4.0);
        egui::Grid::new("tn").num_columns(3).min_col_width(LABELS).spacing([10.0, 6.0]).show(ui, |ui| {
            ui.label("Pack folder");
            path_field(ui, &mut self.tn_pack, "the folder that holds \"SIMM 1-2\" and \"SIMM 3-6\"");
            if ui.button("Choose…").clicked() {
                pick_folder("Choose the pack folder", &mut self.tn_pack);
            }
            ui.end_row();

            ui.label("Output folder");
            path_field(ui, &mut self.tn_out, "where the NOS files go");
            if ui.button("Choose…").clicked() {
                pick_folder("Choose a folder for the cps3-nos files", &mut self.tn_out);
            }
            ui.end_row();
        });
        ui.add_space(6.0);
        let ready = !self.tn_pack.trim().is_empty() && !self.tn_out.trim().is_empty();
        if self.run_button_named(ui, "Write the NOS files", ready, "choose the pack folder and an output folder first")
        {
            let job =
                Job::ToNos(ToNosArgs { pack: self.tn_pack.trim().to_string(), out: self.tn_out.trim().to_string() });
            self.start(job, ctx);
        }
    }
}

impl App {
    /// The SIMM 5 files of the MAME tab's pack, read again when the folder changes.
    fn tm_variant_list(&mut self) -> &[String] {
        let pack = self.tm_pack.trim().to_string();
        if self.tm_variants.0 != pack {
            let mut vs: Vec<String> = Vec::new();
            if let Ok(rd) = std::fs::read_dir(Path::new(&pack).join("SIMM 3-6")) {
                for e in rd.flatten() {
                    let name = e.file_name().to_string_lossy().into_owned();
                    if let Some(v) = name.strip_prefix("SIMM5_Final").and_then(|r| r.strip_suffix(".bin")) {
                        vs.push(v.to_string());
                    }
                }
            }
            vs.sort();
            self.tm_variants = (pack, vs);
            self.tm_variant = 0;
        }
        &self.tm_variants.1
    }

    fn tab_mame(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let busy = self.running();
        let want = if self.tm_from_pack { None } else { question(&self.tm_source, &self.tm_rev, self.tm_game, None) };
        self.tm_rec.update(want, busy, ctx);
        let pack = given(&self.tm_pack).filter(|p| self.tm_from_pack && Path::new(p).is_dir());
        self.tm_info.update(pack.clone(), busy, ctx);

        ui.heading("The widescreen game for MAME and MiSTer");
        ui.label(
            "Makes the widescreen version of a game for MAME, or for the MiSTer with Jotego's jtcps3 core, from your \
             MAME set of the game or from one bank of a Darksoft pack. Works for New Generation, 3rd Strike and both \
             JoJo games (2nd Impact has a wide screen setting of its own; not for Red Earth or 4rd Strike).",
        );
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.label("Take the game from");
            ui.radio_value(&mut self.tm_from_pack, false, "a MAME set");
            ui.radio_value(&mut self.tm_from_pack, true, "a bank of a Darksoft pack");
        });
        ui.add_space(4.0);
        if self.tm_from_pack {
            egui::Grid::new("tm_pack").num_columns(3).min_col_width(LABELS).spacing([10.0, 6.0]).show(ui, |ui| {
                ui.label("Pack folder");
                path_field(ui, &mut self.tm_pack, "the folder that holds \"SIMM 1-2\" and \"SIMM 3-6\" (only read)");
                if ui.button("Folder…").clicked() {
                    pick_folder("Choose the pack folder", &mut self.tm_pack);
                }
                ui.end_row();

                ui.label("Bank");
                let banks = if self.tm_info.current() { self.tm_info.banks.clone() } else { Vec::new() };
                let shown = |k: usize| match banks.get(k) {
                    Some((text, fits, _)) => {
                        format!("{k}: {text}{}", if *fits { "; a widescreen patch fits" } else { "" })
                    }
                    None => k.to_string(),
                };
                egui::ComboBox::from_id_salt("tm_bank")
                    .width(FIELD)
                    .truncate()
                    .selected_text(shown(self.tm_bank))
                    .show_ui(ui, |ui| {
                        for k in 0..8usize {
                            ui.selectable_value(&mut self.tm_bank, k, shown(k));
                        }
                    });
                ui.label("");
                ui.end_row();
            });
            if given(&self.tm_pack).is_none() {
                ui.weak("Choose the pack; the list of banks then says what each holds.");
            } else if pack.is_none() {
                ui.weak("No such folder.");
            } else if !self.tm_info.current() {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.weak("looking at the pack");
                });
            } else if let Some(e) = &self.tm_info.error {
                ui.label(e);
            }
            let variants = self.tm_variant_list().to_vec();
            if variants.len() > 1 {
                egui::Grid::new("tm_variant_row").num_columns(2).min_col_width(LABELS).spacing([10.0, 6.0]).show(
                    ui,
                    |ui| {
                        ui.label("SIMM 5 file");
                        let shown = |k: usize| match k {
                            0 => "whichever (the run stops if they differ in this bank)".to_string(),
                            k => format!("SIMM5_Final{}.bin", variants[k - 1]),
                        };
                        egui::ComboBox::from_id_salt("tm_variant")
                            .width(360.0)
                            .selected_text(shown(self.tm_variant))
                            .show_ui(ui, |ui| {
                                for k in 0..=variants.len() {
                                    ui.selectable_value(&mut self.tm_variant, k, shown(k));
                                }
                            });
                        ui.end_row();
                    },
                );
            }
        } else {
            egui::Grid::new("tm_source").num_columns(3).min_col_width(LABELS).spacing([10.0, 6.0]).show(ui, |ui| {
                ui.label("Set (.zip or folder)");
                path_field(ui, &mut self.tm_source, "your MAME set of the game, e.g. sfiii3nr1.zip");
                ui.horizontal(|ui| {
                    if ui.button("File…").clicked() {
                        pick_file("Choose a MAME set (.zip)", &mut self.tm_source, Some(("MAME set (.zip)", &["zip"])));
                    }
                    if ui.button("Folder…").clicked() {
                        pick_folder("Choose the folder of a MAME set", &mut self.tm_source);
                    }
                });
                ui.end_row();
            });
            self.tm_rec.show_lines(ui, &self.tm_source);
            ui.add_space(4.0);
            egui::Grid::new("tm").num_columns(3).min_col_width(LABELS).spacing([10.0, 6.0]).show(ui, |ui| {
                ui.label("Revision");
                ui.add(
                    egui::TextEdit::singleline(&mut self.tm_rev)
                        .hint_text("only when the set holds several, e.g. 990608")
                        .desired_width(FIELD)
                        .min_size(egui::vec2(FIELD, 0.0)),
                );
                ui.label("");
                ui.end_row();

                ui.label("Game");
                game_combo(ui, "tm_game", &mut self.tm_game, "from the chip names");
                ui.label("");
                ui.end_row();
            });
        }
        ui.add_space(4.0);
        egui::Grid::new("tm_out").num_columns(3).min_col_width(LABELS).spacing([10.0, 6.0]).show(ui, |ui| {
            ui.label("Set with the BIOS chip");
            let hint = if self.tm_from_pack {
                "a MAME set of yours with the game's NO CD BIOS chip (a pack has none)"
            } else {
                "empty: the set itself; or a set of yours that has the NO CD BIOS chip"
            };
            path_field(ui, &mut self.tm_bios, hint);
            ui.horizontal(|ui| {
                if ui.button("File…").clicked() {
                    pick_file(
                        "Choose a MAME set (.zip) that has the NO CD BIOS chip",
                        &mut self.tm_bios,
                        Some(("MAME set (.zip)", &["zip"])),
                    );
                }
                if ui.button("Folder…").clicked() {
                    pick_folder("Choose the folder of a MAME set that has the NO CD BIOS chip", &mut self.tm_bios);
                }
            });
            ui.end_row();

            ui.label("Output folder");
            path_field(ui, &mut self.tm_out, "where the mame and mister folders go");
            if ui.button("Folder…").clicked() {
                pick_folder("Choose the output folder", &mut self.tm_out);
            }
            ui.end_row();

            ui.label("Write");
            ui.horizontal(|ui| {
                ui.radio_value(&mut self.tm_format, Format::Mame, "MAME")
                    .on_hover_text("<output>/mame/<set>.zip under MAME's own chip names.");
                ui.radio_value(&mut self.tm_format, Format::Mister, "MiSTer").on_hover_text(
                    "<output>/mister: an MRA for Jotego's jtcps3 core, its zip, and a README.txt that says where they \
                     go on the SD card. Needs the NO CD BIOS chip.",
                );
                ui.radio_value(&mut self.tm_format, Format::Both, "both");
            });
            ui.label("");
            ui.end_row();
        });
        if self.tm_from_pack {
            ui.weak(
                "From a pack, Darksoft's changes for his BIOS are taken out again, so the game runs on the official \
                 BIOS of the emulator. The BIOS chip is needed for MiSTer, and for New Generation (its game code is \
                 read from the chip); for MAME alone, MAME can take it from your own set of the game.",
            );
        } else {
            ui.weak("Darksoft's changes are not made here: the region is read from the BIOS, as in the official game.");
        }
        // the Makoto fix: where it fits what the game is taken from (a bank that has it keeps it)
        let tm_fits = if self.tm_from_pack {
            self.tm_info.current() && self.tm_info.banks.get(self.tm_bank).is_some_and(|b| b.2 == Makoto::Fits)
        } else {
            self.tm_rec.current() && self.tm_rec.makoto == Some(Makoto::Fits)
        };
        if !tm_fits {
            self.tm_makoto = false;
        }
        ui.add_enabled(tm_fits, egui::Checkbox::new(&mut self.tm_makoto, MAKOTO_BOX))
            .on_hover_text(MAKOTO_HOVER)
            .on_disabled_hover_text(
                "Only for 3rd Strike 990512 without the fix. A bank of a Darksoft pack that has it (his bank 5) keeps \
                 it: only his changes for his BIOS are taken out.",
            );
        ui.add_space(6.0);
        let needs_bios = self.tm_from_pack && self.tm_format != Format::Mame && self.tm_bios.trim().is_empty();
        let source = if self.tm_from_pack { &self.tm_pack } else { &self.tm_source };
        let ready = !source.trim().is_empty() && !self.tm_out.trim().is_empty() && !needs_bios;
        let missing = if needs_bios {
            "the MiSTer files need the BIOS chip: choose a set of yours that has it"
        } else if self.tm_from_pack {
            "choose the pack and an output folder first"
        } else {
            "choose a set and an output folder first"
        };
        if self.run_button(ui, ready, missing) {
            let job = Job::ToMame(if self.tm_from_pack {
                let variant = self.tm_variants.1.get(self.tm_variant.wrapping_sub(1)).cloned();
                ToMameArgs {
                    source: self.tm_pack.trim().to_string(),
                    out: self.tm_out.trim().to_string(),
                    bank: Some(self.tm_bank as i64),
                    gfx_variant: if self.tm_variant == 0 { None } else { variant },
                    bios: given(&self.tm_bios),
                    format: Some(self.tm_format.arg().to_string()),
                    makoto_fix: self.tm_makoto,
                    ..Default::default()
                }
            } else {
                ToMameArgs {
                    source: self.tm_source.trim().to_string(),
                    out: self.tm_out.trim().to_string(),
                    game: game_name(self.tm_game),
                    rev: given(&self.tm_rev),
                    bios: given(&self.tm_bios),
                    format: Some(self.tm_format.arg().to_string()),
                    makoto_fix: self.tm_makoto,
                    ..Default::default()
                }
            });
            self.start(job, ctx);
        }
    }

    fn tab_keyzero(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.heading("Test folder for MAME's key-0 machine (Custom SH2)");
        who(
            ui,
            "For testing a table. Makes a folder for MAME's dead-cart machine (sfiii2n) from a Custom SH2 program \
             file, its table and a key-0 BIOS, and an audit script: run with it, MAME reports every halfword the CPU \
             executed that the table does not call an instruction, and every instruction halfword the program read as \
             data. The report says how to start MAME.",
        );
        ui.add_space(4.0);
        egui::Grid::new("km").num_columns(3).min_col_width(LABELS).spacing([10.0, 6.0]).show(ui, |ui| {
            ui.label("Custom image");
            path_field(ui, &mut self.km_image, "the Custom SH2 program image, e.g. <name>-custom.bin");
            if ui.button("File…").clicked() {
                pick_file("Choose the Custom image", &mut self.km_image, Some(("Program image (.bin)", &["bin"])));
            }
            ui.end_row();

            ui.label("Its table");
            path_field(ui, &mut self.km_table, "its <name>-table.json");
            if ui.button("File…").clicked() {
                pick_file("Choose the table of the image", &mut self.km_table, Some(("Table (.json)", &["json"])));
            }
            ui.end_row();

            ui.label("Key-0 BIOS");
            path_field(ui, &mut self.km_bios, "a Custom SH2 (key 0) BIOS file, 512 KB");
            if ui.button("File…").clicked() {
                pick_file("Choose a Custom SH2 (key 0) BIOS", &mut self.km_bios, None);
            }
            ui.end_row();

            ui.label("Graphics set");
            path_field(ui, &mut self.km_gfx, "empty: none; a set with the graphics chips simm3.0 ... simm5.7");
            ui.horizontal(|ui| {
                if ui.button("File…").clicked() {
                    pick_file(
                        "Choose a MAME set (.zip) with the graphics chips",
                        &mut self.km_gfx,
                        Some(("MAME set (.zip)", &["zip"])),
                    );
                }
                if ui.button("Folder…").clicked() {
                    pick_folder("Choose the folder of a MAME set with the graphics chips", &mut self.km_gfx);
                }
            });
            ui.end_row();

            ui.label("Output folder");
            path_field(ui, &mut self.km_out, "a new folder");
            if ui.button("Folder…").clicked() {
                pick_folder("Choose a new folder", &mut self.km_out);
            }
            ui.end_row();
        });
        ui.add_space(6.0);
        let ready = [&self.km_image, &self.km_table, &self.km_bios, &self.km_out].iter().all(|x| !x.trim().is_empty());
        if self.run_button(ui, ready, "choose the image, its table, the BIOS and a new output folder first") {
            let job = Job::Mame(MameArgs {
                image: self.km_image.trim().to_string(),
                table: self.km_table.trim().to_string(),
                bios: self.km_bios.trim().to_string(),
                gfx: given(&self.km_gfx),
                out: self.km_out.trim().to_string(),
            });
            self.start(job, ctx);
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.poll();

        egui::Panel::top("tabs").show(ui, |ui| {
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.selectable_value(&mut self.tab, Tab::Slots, "Build a pack")
                    .on_hover_text("A new Darksoft pack with the games of your choice, widescreen where a patch fits.");
                ui.selectable_value(&mut self.tab, Tab::Mame, "MAME / MiSTer")
                    .on_hover_text("The widescreen game for MAME or the MiSTer, from a MAME set or a pack.");
                ui.selectable_value(&mut self.tab, Tab::Nos, "cps3-nos")
                    .on_hover_text("The files of a cps3-nos kit from a Darksoft pack.");
                ui.selectable_value(&mut self.tab, Tab::Advanced, "Advanced").on_hover_text(
                    "Tools for people who make or check program files: tables, conversions, checks, packs edited in \
                     place.",
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("About / how it works").clicked() {
                        self.show_about = true;
                    }
                });
            });
            if self.tab == Tab::Advanced {
                ui.add_space(2.0);
                ui.horizontal(|ui| {
                    ui.add_space(12.0);
                    ui.selectable_value(&mut self.adv, Adv::Table, "Instruction table");
                    ui.selectable_value(&mut self.adv, Adv::Convert, "Convert a program file");
                    ui.selectable_value(&mut self.adv, Adv::Check, "Check");
                    ui.selectable_value(&mut self.adv, Adv::PackEdit, "Edit a pack in place");
                    ui.selectable_value(&mut self.adv, Adv::Apart, "Take a bank apart");
                    ui.selectable_value(&mut self.adv, Adv::KeyZero, "MAME key-0 test");
                });
            }
            ui.add_space(4.0);
        });

        egui::Panel::bottom("report").resizable(true).default_size(330.0).show(ui, |ui| {
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.strong("Report");
                if ui.button("Copy").clicked() {
                    ctx.copy_text(self.log.clone());
                }
                if ui.add_enabled(!self.running(), egui::Button::new("Clear")).clicked() {
                    self.log.clear();
                }
            });
            ui.add_space(2.0);
            egui::ScrollArea::both().auto_shrink([false, false]).stick_to_bottom(true).show(ui, |ui| {
                let mut text: &str = &self.log;
                ui.add(
                    egui::TextEdit::multiline(&mut text).font(egui::TextStyle::Monospace).desired_width(f32::INFINITY),
                );
            });
        });

        egui::CentralPanel::default_margins().show(ui, |ui| {
            // every tab keeps its own place
            let place = (self.tab as u8, if self.tab == Tab::Advanced { self.adv as u8 } else { 0 });
            egui::ScrollArea::vertical().id_salt(place).auto_shrink([false, false]).show(ui, |ui| match self.tab {
                Tab::Slots => self.tab_slots(ui, &ctx),
                Tab::Mame => self.tab_mame(ui, &ctx),
                Tab::Nos => self.tab_nos(ui, &ctx),
                Tab::Advanced => match self.adv {
                    Adv::Table => self.tab_set(ui, &ctx),
                    Adv::Convert => self.tab_convert(ui, &ctx),
                    Adv::Check => self.tab_check(ui, &ctx),
                    Adv::PackEdit => self.tab_pack_edit(ui, &ctx),
                    Adv::Apart => self.tab_apart(ui, &ctx),
                    Adv::KeyZero => self.tab_keyzero(ui, &ctx),
                },
            });
        });

        if self.show_about {
            egui::Window::new("About the CPS3 Conversion Tool / how it works")
                .collapsible(false)
                .resizable(true)
                .default_width(720.0)
                .default_height(560.0)
                .open(&mut self.show_about)
                .show(&ctx, |ui| {
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        ui.label(ABOUT);
                        ui.add_space(6.0);
                        ui.weak(format!("cps3table {} (AGPL-3.0-or-later)", env!("CARGO_PKG_VERSION")));
                    });
                });
        }
    }
}

/// Open the window and run it until it is closed.
pub fn run() -> Result<(), String> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("CPS3 Conversion Tool")
            .with_inner_size([980.0, 800.0])
            .with_min_inner_size([760.0, 560.0]),
        ..Default::default()
    };
    eframe::run_native("cps3table", options, Box::new(|_cc| Ok(Box::new(App::new())))).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hint_fields() {
        assert_eq!(tokens("0600F1B2\n0600F200\n"), vec!["0600F1B2", "0600F200"]);
        assert_eq!(
            tokens(" 0611C8C0 - 0611C8C7 ,06001660-06001660;\t06001670"),
            vec!["0611C8C0-0611C8C7", "06001660-06001660", "06001670"]
        );
        assert!(tokens(" \n ").is_empty());
    }

    #[test]
    fn empty_fields_and_choices() {
        assert_eq!(given("  "), None);
        assert_eq!(given(" _MakotoFIX "), Some("_MakotoFIX".to_string()));
        assert_eq!(game_name(0), None);
        assert_eq!(game_name(1), Some("sfiii2".to_string()));
        assert_eq!(game_name(GAMES.len()), Some("warzard".to_string()));
        // the box that lets to-darksoft write is off until the user ticks it
        let app = App::new();
        assert!(!app.td_write && !app.cb_write);
        // the widescreen patch is not applied, and SIMM 1's sum byte is the one the SIMM check expects
        assert!(!app.set_widescreen && !app.td_widescreen && !app.td_simm1_darksoft);
        // nor is the Makoto fix put in
        assert!(!app.set_makoto && !app.td_makoto && !app.tm_makoto && !app.sl_makoto.iter().any(|&m| m));
        // Darksoft's changes and the sum bytes are on, as on the command line; not so in the first tab
        assert!(app.td_ultrabios && app.td_sums && !app.set_ultrabios);
        assert!(app.sl_ultrabios && app.sl_sums && !app.sl_nos_on);
    }

    #[test]
    fn the_slots_tab_makes_the_arguments_of_slots() {
        let mut app = App::new();
        app.sl_pack = " /packs/mine ".to_string();
        app.sl_out = " /packs/new ".to_string();
        app.sl_nos = "/packs/nos".to_string();
        app.add_set(" /sets/jojo.zip ");
        app.add_set("/sets/jojo.zip"); // a set is in the list once
        assert_eq!(app.sl_sets.len(), 1);
        assert_eq!(app.sl_sets[0].name(), "jojo.zip");
        app.sl_slots[1] = SlotChoice::Bank(5);
        app.sl_slots[3] = SlotChoice::Set("/sets/jojo.zip".to_string());
        app.sl_wide[1] = true;
        app.sl_wide[2] = true; // "as the pack has it" with widescreen: the pack's own bank 2, patched (no --slot 2)
        let a = app.slots_args(false);
        assert_eq!(a.out, "/packs/new");
        assert_eq!(a.pack.as_deref(), Some("/packs/mine"));
        assert_eq!(a.slot, vec!["1=bank:5".to_string(), "3=/sets/jojo.zip".to_string()]);
        assert_eq!(a.widescreen.as_deref(), Some("1,2"));
        // without a pack that slot is empty and gets nothing
        app.sl_pack.clear();
        assert_eq!(app.slots_args(false).widescreen.as_deref(), Some("1"));
        app.sl_pack = "/packs/mine".to_string();
        app.sl_wide[2] = false;
        assert!(a.ultrabios && a.sums && !a.write && a.nos.is_none() && a.game.is_empty() && a.rev.is_empty());
        // a merged set: the revision picked goes with every slot that uses it; none picked, none passed
        app.sl_sets[0].revs = vec!["(__990512)".to_string(), "(__990608)".to_string()];
        assert_eq!(app.sl_sets[0].what(), "holds several revisions: choose one");
        app.sl_slots[5] = SlotChoice::Set("/sets/jojo.zip".to_string());
        assert!(app.slots_args(false).rev.is_empty());
        app.sl_sets[0].rev = Some("(__990608)".to_string());
        assert_eq!(app.slots_args(false).rev, vec!["3=(__990608)".to_string(), "5=(__990608)".to_string()]);
        app.sl_sets[0].rev = Some(String::new());
        assert_eq!(app.sl_sets[0].rev_text().as_deref(), Some("()"));
        app.sl_sets[0].revs.clear();
        app.sl_sets[0].rev = None;
        app.sl_slots[5] = SlotChoice::Keep;
        // the NOS folder counts only with its box ticked; "Make the pack" is the same with write
        app.sl_nos_on = true;
        app.sl_wide[1] = false;
        let a = app.slots_args(true);
        assert!(a.write && a.widescreen.is_none());
        assert_eq!(a.nos.as_deref(), Some("/packs/nos"));
        // nothing fits while nothing is known about the pack or the set
        assert!(!app.slot_fits(2, &SlotChoice::Keep) && !app.slot_fits(1, &SlotChoice::Bank(5)));
        assert!(!app.slot_fits(3, &SlotChoice::Set("/sets/jojo.zip".to_string())));
        assert!(!app.slot_makoto_fits(2, &SlotChoice::Keep));
        // the Makoto fix: --makoto-fix, and "as the pack has it" with it is the pack's own bank
        app.sl_makoto[6] = true;
        app.sl_makoto[3] = true;
        let a = app.slots_args(false);
        assert_eq!(a.makoto_fix.as_deref(), Some("3,6"));
        assert_eq!(a.slot, vec!["1=bank:5".to_string(), "3=/sets/jojo.zip".to_string()]);
    }

    #[test]
    fn lines_shown_next_to_the_source() {
        let l = |x: &[&str]| x.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let lines = l(&[
            "chips: sfiii3-simm1.0, sfiii3-simm1.1",
            "Street Fighter III 3rd Strike: 2 program SIMM(s), stored XORed whole with the key A55432B4 0C129981",
            "recognized: Street Fighter III 3rd Strike 990512, the official program (checksum)",
            "Darksoft's changes for his BIOS: 9 halfwords",
            "  2 literal(s) 0001FECB -> 0207F000 (region from the RAM byte the BIOS menu sets) at 06005160, 060053B8",
            "  his Makoto fix (the Ken vs Makoto reset; the date reads 99.05.12): 0613D9D4, 0613D9D8, 0638FC62",
            "Makoto fix: Darksoft's fix of the Ken vs Makoto reset is in this program",
            "widescreen patch: bank5-sfiii-3rd-strike fits this program (made for Street Fighter III 3rd Strike 990512: 39 places, 8202 bytes)",
        ]);
        let found = Identified { patch: Some("bank5-sfiii-3rd-strike".to_string()), makoto: Some(Makoto::Applied) };
        let (shown, fits, makoto) = recognition_lines("/sets/sfiii3nr1.zip", &lines, Ok(found));
        assert!(fits);
        assert_eq!(makoto, Some(Makoto::Applied));
        assert_eq!(shown, vec![lines[2].clone(), lines[6].clone(), lines[7].clone()]);
        // none fits: the line that says why, and the list of the patches there are
        let lines = l(&[
            "recognized: JoJo's Venture 990128, the official program (checksum)",
            "widescreen patch: none fits this program (the nearest, bank4-jojos-bizarre-adventure, fits at 9 of its 38 places: another revision)",
            "  patches there are for: Street Fighter III New Generation 970204; Red Earth / Warzard 961121",
        ]);
        let (shown, fits, _) = recognition_lines("jojo.zip", &lines, Ok(Identified::default()));
        assert!(!fits);
        assert_eq!(shown, lines);
        // a plain image is not looked up by checksum: its first line, without the path
        let lines = l(&[
            "/x/bank5.bin: taken as a plain (Standard SH2) program of Street Fighter III 3rd Strike",
            "widescreen patch: bank5-sfiii-3rd-strike is already in this program (made for Street Fighter III 3rd Strike 990512)",
        ]);
        let (shown, fits, _) = recognition_lines("/x/bank5.bin", &lines, Ok(Identified::default()));
        assert!(!fits);
        assert_eq!(shown[0], "taken as a plain (Standard SH2) program of Street Fighter III 3rd Strike");
        assert_eq!(shown[1], lines[1]);
        // an error is shown as it is
        let (shown, fits, makoto) =
            recognition_lines("x.zip", &[], Err("x.zip: not a folder and not a .zip".to_string()));
        assert_eq!((shown, fits, makoto), (l(&["x.zip: not a folder and not a .zip"]), false, None));
        // no source, or one that is not there: nothing to ask
        assert_eq!(question("  ", "", 0, None), None);
        assert_eq!(question("/no/such/set.zip", "", 0, None), None);
        let q = question(env!("CARGO_MANIFEST_DIR"), " 990608 ", 3, Some(true)).unwrap();
        assert_eq!((q.rev.as_deref(), q.game.as_deref(), q.ultrabios), (Some("990608"), Some("sfiii3"), Some(true)));
    }

    #[test]
    fn output_folder() {
        assert_eq!(out_folder(" /tmp/x ", "/a/b.bin"), "/tmp/x");
        assert_eq!(out_folder("", "/a/b.bin"), "/a");
        assert_eq!(out_folder("", "b.bin"), ".");
    }
}
