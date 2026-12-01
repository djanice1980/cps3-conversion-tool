# CPS3 Conversion Tool

Converts CPS-3 arcade game programs between the forms they are used in: an official MAME set, a bank of a
Darksoft UltraSIMM pack (for a Standard SH2 board and for a Custom SH2 board), a MAME set, and files for the
MiSTer core. On the way it can put in the widescreen patch of the
[CPS-3 widescreen project](https://github.com/djanice1980/CPS3-widescreen), and it corrects the mistakes found
in the instruction tables of Darksoft's Custom SH2 files. It can also make a new pack with the game of your
choice in each of the eight slots, and write the files of a cps3-nos kit from a pack. One program with a window
and a command line; the program file is called `cps3table`.

The window has three tabs for the jobs most people come for: **Build a pack** (a new Darksoft pack, the game of
your choice in each slot, with widescreen), **MAME / MiSTer** (the widescreen game for MAME or the MiSTer, from
your MAME set or from a bank of a Darksoft pack) and **cps3-nos** (the files of a cps3-nos kit from a pack). The
tab **Advanced** holds the tools for people who make or check Custom SH2 program files: the instruction table,
converting a program file, checking one, editing a pack in place, taking a bank apart, and MAME's key-0 test.

![Build a pack after a run](docs/img/01-build-a-pack.png)

Start with [Common jobs, step by step](#common-jobs-step-by-step) if you came to get something done.

What is underneath: a CPS-3 security cart with its key lost ("dead", key 0) and Darksoft's Custom SH2 files work
the same way: the CPU XORs a halfword with a mask of its address when it **fetches** it as an instruction, and
reads data as it is stored. To write a program for such a CPU you need a table that says, halfword by halfword,
what is an instruction. This tool makes that table from the program alone, and checks an existing one. It needs
no play tracing and no emulator.

It is a Rust port of `tools/cps3table.py` (with `sh2map.py` and `cps3crypt.py`) of the CPS-3 widescreen project,
and writes the same files, byte for byte (see [Checked against the Python tool](#checked-against-the-python-tool)).

This repository holds no program images or other dumps of games. The program images the tool writes hold game
data: keep them to yourself. `patches/` holds the ten widescreen patch files of the CPS-3 widescreen project
(its own, published AGPL files: the places a patch changes, the bytes it expects there and the bytes it puts
there); they are built into the program.

## Download

Ready-made programs are on the releases page: https://github.com/djanice1980/cps3-conversion-tool/releases/latest

- **Linux (x86_64):** download `cps3-conversion-tool-<version>-linux-x86_64.tar.gz`, then in a terminal:

      tar xzf cps3-conversion-tool-<version>-linux-x86_64.tar.gz
      cd cps3-conversion-tool-<version>-linux-x86_64
      ./cps3table

  That opens the window. It runs on distributions from 2020 on (it needs glibc 2.31 or newer: Ubuntu 20.04,
  Debian 11, Fedora 32 and anything later) with a normal desktop (Wayland or X11, OpenGL). Nothing has to be
  installed.
- **Windows (64-bit):** download `cps3-conversion-tool-<version>-windows-x86_64.zip`, unpack it (right click,
  "Extract All"), and double-click `cps3table.exe` in the unpacked folder. Nothing has to be installed. The
  program is not signed, so Windows may show "Windows protected your PC" the first time: click "More info",
  then "Run anyway".
- **macOS:** there is no download. Building it yourself ([Build](#build)) may work; I have not tried.

`<version>` stands for the number in the file name, for example `0.1.0`. Each release lists the SHA-256 sums of
its files (`SHA256SUMS.txt`). To check a download on Linux: `sha256sum <file>`; on Windows, in PowerShell:
`Get-FileHash <file>`.

In the commands of this page, `./cps3table` means the program you downloaded, run from its folder. On Windows
write `cps3table.exe` instead, in a Command Prompt opened in the unpacked folder. If you built it yourself, it
is `./target/release/cps3table`.

What was tested: the Linux file in a bare Ubuntu 20.04 system and on a current desktop; the Windows file under
Wine 11 only, not yet on a real Windows PC. In both, the command line wrote the same files as the Python tool,
and the window opened.

## Build

You only need this if you want to change the program or there is no download for your system. Built on Linux;
the Windows program is cross-built from Linux (`release/build-windows.sh`). Building on Windows or macOS itself
has not been tried.

You need Rust. To see whether you have it:

    cargo --version

If that prints a version, skip to the build. If not, install Rust from <https://rustup.rs> with its one-line
installer (it installs into your home folder, no root needed), then open a new terminal:

    curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh

Then get this project and build it. With git:

    git clone https://github.com/djanice1980/cps3-conversion-tool.git
    cd cps3-conversion-tool
    cargo build --release

Without git: on the project's GitHub page press the green "Code" button, choose "Download ZIP", unpack it, open
a terminal in the unpacked folder and run the last of the three lines.

The program is `target/release/cps3table` (about a minute for the first build; the crates it needs are
downloaded from crates.io by cargo). Nothing else has to be installed to build it. To run the window on Linux you
need what any desktop has: Wayland or X11, OpenGL, and for the file choosers the desktop's file-chooser portal
(xdg-desktop-portal; KDE and GNOME ship it).

    cargo test --release      # the tests that need no game data

## Common jobs, step by step

Six jobs people ask for, each shown two ways that do the same thing: **in the window**, and **as a command**
of the same program (`./cps3table` followed by words; [Download](#download) says how to write that on your system). Text in
`<angle brackets>` is a placeholder you replace. What happens underneath is explained in the full guide of the
CPS-3 widescreen project, [https://github.com/djanice1980/CPS3-widescreen/blob/main/docs/cps3table.md](https://github.com/djanice1980/CPS3-widescreen/blob/main/docs/cps3table.md); its Python tool
takes the same commands.

**Before any job that touches a Darksoft pack: make a copy of the pack folder and work on the copy.** The pack
folder is the one that holds `SIMM 1-2` and `SIMM 3-6`. Keep the original untouched; job 3 needs it. The tool
writes into the pack you name and nowhere else, and only when you tick "really write" (window) or add `--write`
(command). Job 6 is the exception that needs no copy: it only reads the pack and makes a new pack folder.

What is in which bank of the pack, and what the tool needs for it:

| Bank | Game | Revision | Your MAME NO CD set of that revision | `--game` name | Widescreen patch |
|---|---|---|---|---|---|
| 0 | Street Fighter III: New Generation | 970204 | `sfiiin` or `sfiiina` | `sfiii` | yes |
| 1 | Warzard / Red Earth | 961121 | `redearthn` | `redearth` | yes |
| 2 | Street Fighter III: 2nd Impact | 970930 | `sfiii2n` | `sfiii2` | not needed (the game has its own setting) |
| 3 | JoJo's Venture | 981202 | `jojonr2` | `jojo` | yes |
| 4 | JoJo's Bizarre Adventure (HFTF) | 990913 | `jojobanr2` | `jojoba` | yes |
| 5 | Street Fighter III: 3rd Strike, with Darksoft's Makoto fix | 990512 | `sfiii3nr1` | `sfiii3` | yes |
| 6 | 3rd Strike, "Makoto Fix" (Capcom's own fixed revision) | 990608 | `sfiii3n` (program only) | `sfiii3` | yes |
| 7 | 4rd Strike (a hack) | based on 990608 | none | `sfiii3` | yes |

A widescreen patch fits one revision only. If your set is another revision, the tool says "none fits" and
writes nothing; use the bank's own program instead (job 1, "without an official set").

**3rd Strike, the Makoto fix and the two revisions.** In 3rd Strike 990512 the game resets when Ken's neutral
throw KOs Makoto. Capcom fixed that in 990608, which also changed the game's balance (Oro's and Urien's
unblockables, for one), so tournaments play 990512 with Darksoft's fix of the reset: one halfword of data
(0638FC62: 000A becomes 000B) and two dots in the date the game shows, which then reads 99.05.12. His notes to
his UniCD images describe it; the same three halfwords are in bank 5 of his UltraSIMM packs (2021-01-09 and
2021-04-02). So **bank 5 is the tournament version**, and **bank 6, which he calls "Makoto Fix", is Capcom's
990608** with only his changes for his BIOS. The tool puts his fix in as part of his changes (`--ultrabios`,
on in `to-darksoft` and `slots`), so a 990512 set written into a pack gets it. Where his changes are not made,
`--makoto-fix` puts it in: in `to-mame` (from a set; a pack bank that has it keeps it), in `table`, in
`to-darksoft --no-ultrabios`, and in `slots` as `--makoto-fix N,N|all`. It fits 990512 only, and the tool stops
for any other program. In the window it is the box **Put in Darksoft's Makoto fix** (**Makoto fix** per slot in
**Build a pack**), which can be ticked only where the fix fits and is not in already. `identify` and `pack-list`
say where it fits or is in.

Tested in MAME (machine `sfiii3nr1`, a two-player match with Makoto's health set to 1, so that the first knee
of Ken's neutral throw is the KO): on the official 990512 the game stops for good 127 frames after the KO, when
the throw lets go. It takes an illegal-instruction exception with the program counter at 00140013 and sits in
the loop every fatal error of the game ends in; on a board that shows as a reset. With the fix, on the same
inputs, Makoto falls, Ken wins the round and round 2 starts. Two controls on the official program run on
normally: a punch as the KO, and the same throw without the KO. The halfword at 0638FC62 is the row Makoto's
"caught by Ken's knee bash" script jumps to when she is dead: Capcom's 10 is the release row itself, so the row
that sets up her fall never runs and the game calls through an empty table entry; 11 is the row the other
characters' scripts point at. Not tested on a board, and only with the first knee as the KO.

**Newer revisions of the two JoJo games.** The pack's Standard SH2 files hold older revisions of them. There
are widescreen patches for three newer ones as well, so you can put a newer revision into the bank instead, from
your own set, with the same command as any other game:

| Bank | Game | Newer revision | Your MAME NO CD set | Note |
|---|---|---|---|---|
| 3 | JoJo's Venture | 990128, the last one | `jojon` | |
| 4 | JoJo's Bizarre Adventure (HFTF) | 990927 | `jojobanr1` | |
| 4 | JoJo's Bizarre Adventure (HFTF) | 991015, the last one | `jojoban` (Japan) or `jojoba` (Europe): the same game chips | Darksoft made no version of this revision; his changes are made in it by the same rules as in 990927 |

The chips of all three HFTF revisions have the same file names. `identify` (window: the lines under the
loaded set) says which revision a set holds.

The 990913 revision of HFTF that the pack holds can jump to address 0 in a long two-player game (it does so
without any patch too; [README](https://github.com/djanice1980/CPS3-widescreen#status-and-known-issues)).

### Job 1: a Standard SH2 Darksoft pack with widescreen, all fixes, and the region from UltraBIOS

### Job 2: the same for a Custom SH2 board

These are one job. A Darksoft pack holds every game twice, as `Standard SH2` files and as `Custom SH2` files,
and the tool writes both in the same run. Which ones you flash depends on your board (the last step).

**The whole pack in one go:** if all you want is the complete widescreen pack, the CPS3 Widescreen app of the
CPS-3 widescreen project does all eight banks from your Darksoft pack with one button ([README, "The app"](https://github.com/djanice1980/CPS3-widescreen#the-app)).
The steps below do the same game by game, and can start from your own official sets.

**One game, in the window:** the tab **Build a pack** does this too, and more safely, as it writes a new pack
folder (job 6). The steps here change a copy of your pack in place.

1. Open the tab **Advanced**, then **Edit a pack in place**, and go to its part **Set or program into a bank**.
2. **Source:** choose your set of the game (the `.zip`). Below the field the tool says what it recognized and
   whether a widescreen patch fits.
3. Tick **Apply the widescreen patch**.
4. **Pack folder (a copy):** choose the copy of your pack. **Bank:** the game's bank from the table above.
5. Leave **Darksoft's changes for his BIOS** ticked. That is what makes the game take its region from the
   UltraBIOS menu.
6. Leave **sum bytes for the test menu's SIMM check** ticked, and **SIMM 1's sum byte** on "as the SIMM check
   expects".
7. If your pack has two SIMM 5 files (the 2021-04-02 pack has `SIMM5_Final_MakotoFIX.bin` and
   `SIMM5_Final_reTHIRD.bin`), write under **SIMM 5 variant** which one gets the game's graphics: the text
   between "Final" and ".bin", for example `_reTHIRD`. Otherwise the run stops and says so.
8. Tick **really write into the pack (it must be a copy)** and press **Run and write into the pack**. The
   report at the bottom ends with "bank N of ... written".

![Edit a pack in place after a run](docs/img/03-pack-edit.png)

**One game, as a command:**

```bash
./cps3table to-darksoft <your set>.zip --pack "<copy of the pack>" --bank <bank> --widescreen --write
```

For bank 6 add `--no-gfx`, so the bank keeps its own graphics (in the 2021-01-09 pack 8,428 bytes of its SIMM 5
differ from Capcom's; what that change does I do not know). For a pack with two SIMM 5 files add
`--gfx-variant <the text between "Final" and ".bin">`, as in step 7.

**Without an official set**, take the program out of the pack itself and put it back patched. Two commands per
bank; the `--game` name is in the table:

```bash
./cps3table from-darksoft "<original pack>" --bank <bank> --out banks
```

```bash
./cps3table to-darksoft banks/bank<bank>-standard.bin --game <name> --pack "<copy of the pack>" --bank <bank> --widescreen --no-gfx --write
```

In the window: the first is **Advanced**, **Take a bank apart**, the second is the same steps as above with `banks/bank<bank>-standard.bin` as the **Source**, the game picked under **Game**, and
**leave the bank's graphics as they are** ticked.

**Bank 2, 2nd Impact,** gets no widescreen patch, but its Standard SH2 file has a fix (348 instructions that
Darksoft's file still holds encrypted). **Build a pack** and `slots` make that fix by themselves: every slot of the
new pack that holds Darksoft's Standard file of 2nd Impact gets the Standard program made anew from the bank's
own Custom program, which is the official program with his changes. The plan says so for each such slot; the
box **correct Darksoft's Standard SH2 file of 2nd Impact** (`--no-standard-fix` as a command) turns it off. No
set of yours is needed for it, and the graphics stay as they are. From your official set it is the same program:

```bash
./cps3table to-darksoft sfiii2n.zip --pack "<copy of the pack>" --bank 2 --write
```

or from the pack alone, three commands:

```bash
./cps3table from-darksoft "<original pack>" --bank 2 --out banks
```

```bash
./cps3table convert banks/bank2-custom.bin --to standard --out banks
```

```bash
./cps3table to-darksoft banks/bank2-custom-standard.bin --game sfiii2 --pack "<copy of the pack>" --bank 2 --no-gfx --write
```

**What "all fixes" means here.** Each bank written this way has:

- the widescreen patch (a SCREEN MODE item in the game's test menu; nothing changes until you set it to WIDE);
- the Custom SH2 file stored with the tool's own instruction table, which does not have the mistakes found in
  Darksoft's tables ([README, "Corrections to the Darksoft files"](https://github.com/djanice1980/CPS3-widescreen#corrections-to-the-darksoft-files));
- for 2nd Impact, the correctly decoded Standard SH2 file;
- the byte sums the test menu's SIMM check expects, SIMM 1 included (Darksoft's own files show SIMM 1 NG);
- Darksoft's own changes for his BIOS, so the region and the no-CD setting come from the UltraBIOS menu.

**Which files to flash:**

- Standard SH2 board (the CPU replaced by a plain SH-2): the four files in `SIMM 1-2/Standard SH2`, and the
  files in `SIMM 3-6`.
- Custom SH2 board (Capcom's security CPU, key 0): the four files in `SIMM 1-2/Custom SH2`, and the files in
  `SIMM 3-6`.

Flash them the way you flash any Darksoft pack. Then turn widescreen on in each game
([README, "Turning widescreen on"](https://github.com/djanice1980/CPS3-widescreen#turning-widescreen-on)).

Before you trust a Custom SH2 pack, check each bank you wrote:

```bash
./cps3table check --pack "<copy of the pack>" --bank <bank>
```

The line that matters is "reached from references, stored PLAIN in the Custom image": it must say 0. A
widescreen bank also shows a few halfwords under the other headings (filler instructions of the patch, and one
value of the game that the patch no longer uses); those are expected. Know the limit: everything here was
tested in MAME, on a model of the security CPU. None of it has run on a real board with that CPU.

Tested on a copy of the 2021-01-09 pack: the job was run for all eight banks, banks 1, 5 and 6 from official
sets, banks 0, 1, 3, 4 and 7 from the pack's own programs, bank 2 from the pack's own Custom file. Every
Standard SH2 file came out byte for byte as in the CPS-3 widescreen project's released pack, the sum bytes apart.
The Custom SH2 files of six banks were run in MAME against the released pack's
([section 8](https://github.com/djanice1980/CPS3-widescreen/blob/main/docs/cps3table.md#8-the-widescreen-patch-for-an-official-game) has the numbers). No official sets of New Generation,
JoJo's Venture 981202 and JoJo HFTF 990913 were at hand, so for those three only the road "without an official
set" was run.

### Job 3: back to Darksoft's own pack

If you worked on a copy, your original pack is still Darksoft's own, and the simplest way back is to flash the
original. To turn a changed pack back into his, copy his banks over it.

**In the window:** tab **Advanced**, **Edit a pack in place**, part **Copy a bank from another pack** (scroll
down). **Source pack folder:** your untouched original. **Target pack (a copy):** the pack you changed.
**Bank:** "all eight banks" (or just one). For a pack with two SIMM 5 files, write one of them under **SIMM 5
variant** (for example `_reTHIRD`). Press Run once with the write box unticked: the report says for every bank
how many bytes differ. Then tick **really write into the target pack** and press Run again.

![Copying all eight banks back, dry run](docs/img/04-copy-bank.png)

**As a command:**

```bash
./cps3table copy-bank "<original pack>" --pack "<the pack you changed>" --bank all --write
```

Without `--write` it only reports. `--bank 5` instead of `--bank all` puts back one game. A pack with two SIMM 5
files needs `--gfx-variant` (window: **SIMM 5 variant**), and one run copies that one SIMM 5 file: run it once
for each, or add `--no-gfx` when you only changed programs. Afterwards a second
run without `--write` says "the bank holds it already" for every part: the pack is his again, byte for byte.
[Section 9](https://github.com/djanice1980/CPS3-widescreen/blob/main/docs/cps3table.md#9-darksofts-own-versions-going-back-to-them-and-making-them-again) has more, including how to
make his Standard SH2 file from an official set.

Tested: after `--bank all --write` from the stock pack into a pack with rewritten banks, all eight banks of
both program kinds and all four graphics SIMMs were identical to the stock pack.

### Job 4: MiSTer files, widescreen, without the UltraBIOS region change

A MiSTer runs the game with the official BIOS, and Darksoft's region change reads memory that only his BIOS
fills. So this job does not make his changes: the region stays where the official game reads it, and the core's
"BIOS region" setting works as for the unpatched game. (Jotego's jtcps3 core decrypts the program with the
game's key, as MAME does, so it takes neither the Standard nor the Custom file of a pack, but the set in its
original encrypted form. The tool writes that.)

The game comes from your MAME set of it, or from a bank of a Darksoft pack. From a pack, the tool first takes
Darksoft's changes for his BIOS out again (the region and no-CD reads, his revision changes, the cart ID, the
SIMM sum bytes), so the program is the official one, plus the widescreen patch. His Makoto fix in bank 5 stays:
it fixes the game, and has nothing to do with his BIOS (for your own 990512 set, tick **Put in Darksoft's Makoto
fix**, `--makoto-fix`). The cart ID matters: the
official BIOS compares the game code in it with its own and shows "There is not enough memory installed on the
PCB" when they differ, and Darksoft sets the 3rd Strike code in every bank. The MiSTer files need the game's NO CD
BIOS chip, and a pack has none, so name a MAME set of yours that has it.

**In the window:** tab **MAME / MiSTer**.

1. **Take the game from:** "a MAME set" (then **Set:** your set of the game) or "a bank of a Darksoft pack"
   (then **Pack folder:** the pack, which is only read, and **Bank:** the game; the list says what each bank
   holds).
2. **Set with the BIOS chip:** empty for a MAME set that holds the chip; for a pack, a MAME set of yours with
   the game's NO CD BIOS chip.
3. **Output folder:** any new folder.
4. **Write:** "MiSTer" or "both" (MAME and MiSTer). Press **Run**.

![The MAME / MiSTer tab, from a bank of a pack, after a run](docs/img/02-mame-from-pack.png)

**As a command,** from a set or from a bank of a pack:

```bash
./cps3table to-mame <your set>.zip --out <folder> --format mister
```

```bash
./cps3table to-mame "<pack folder>" --bank <bank> --bios <a set of yours with the BIOS chip>.zip --out <folder> --format mister
```

`--format both` writes the MAME set as well (`--mister` means the same).

In `<folder>/mister` you get `_Arcade/_CPS3 Widescreen/<game> (widescreen).mra`, `games/mame/<name>.zip` and a
`README.txt`. Copy the two folders to the root of the MiSTer's SD card (`/media/fat`). The jtcps3 core must
already be installed, and while it is in beta it needs `jtbeta.zip` in `games/mame`, as Jotego's own CPS3 MRAs
do. Then set SCREEN MODE to WIDE in the game's service menu.

- The set must hold the game's NO CD BIOS chip. If the tool says it found none, name another set of yours
  that has it: `--bios <that set>.zip` (window: **Set with the BIOS chip**).
- It works for New Generation, JoJo's Venture 981202 and 990128, JoJo HFTF 990913, 990927 and 991015, and 3rd Strike
  990512 and 990608; from a pack, for banks 0 and 3 to 6. Not for Red Earth (its patch needs a second program SIMM, which the Red Earth machine does not have) and not for
  4rd Strike (bank 7, not an official game). For those two, the CPS3 Widescreen app makes MiSTer files from a Darksoft
  pack ([README, "MiSTer"](https://github.com/djanice1980/CPS3-widescreen#mister)); they carry Darksoft's region change.
- New Generation (bank 0) from a pack always needs **Set with the BIOS chip**: the tool does not know its game
  code, so it reads it from that chip.
- When a pack has two SIMM 5 files that differ in the bank, pick one under **SIMM 5 file** (`--gfx-variant`).
  In the 2021-04-02 pack they differ only in bank 6.

Tested as far as it can be without a MiSTer: the tool assembles the MRA the way MiSTer does and checks that
the result decrypts to the patched program and a valid BIOS, and the zip holds the same chips as the MAME set
of job 5a, which was run. It has not been run on a MiSTer. From a pack (the 2021-04-02 pack): bank 5 keeps
Darksoft's Makoto fix (a fix of the game, not one of his changes for his BIOS) and gives the same MAME set, chip
for chip, as the official 3rd Strike 990512 set with `--makoto-fix`; bank 6's program is the official 990608
one, byte for byte, with the bank's own graphics; bank 4 boots in MAME
(`jojobanr2`, with the NO CD BIOS chip of a European set). Banks 0 and 3 could not be run: no NO CD BIOS chip of
New Generation or JoJo's Venture was at hand.

### Job 5: MAME, widescreen, without the UltraBIOS region change

MAME can run a CPS-3 game two ways, and "Custom SH2" can mean either. Pick the one you want.

**5a. The normal MAME set** (MAME's machine for the game, with its real key: this is what plays the game).
Same run as job 4, with **Write** on "MAME" (the default; `--format mame`). It works from a set or from a bank
of a pack. From a pack, **Set with the BIOS chip** is optional here, except for New Generation: MAME takes the
BIOS chip from your own set of the game when you give both folders in `-rompath` (separated by `;`).

```bash
./cps3table to-mame <your set>.zip --out <folder>
```

```bash
./cps3table to-mame "<pack folder>" --bank <bank> --out <folder>
```

It writes `<folder>/mame/<MAME set>.zip` and prints the line that starts it, for example:

```bash
mame sfiii3nr1 -rompath "<folder>/mame" -nvram_directory "<folder>/mame/nvram"
```

Use that line as it is. The separate `nvram` folder matters: MAME keeps a copy of a CPS-3 game's program in
`nvram/<set>` and boots from that copy from then on, so a folder shared with the unpatched game runs whichever
of the two was there first. MAME will say the program chips have wrong checksums; that is expected. In the
game: F2, SCREEN MODE, WIDE, save.

**5b. The key-0 form, as a board with the security CPU runs it** (MAME's dead-cart machine, `sfiii2n`). This is
for testing a Custom SH2 image, not for playing. You need a BIOS for a key-0 cart, from your own board
(guide, section 2). Two steps:

```bash
./cps3table table <your set>.zip --widescreen --images --out wide
```

```bash
./cps3table mame wide/<name>-custom.bin --table wide/<name>-table.json --bios <key-0 BIOS file> --gfx <your set>.zip --out mametest
```

The second command prints the two MAME lines to run it, plain and with the audit
([section 5](https://github.com/djanice1980/CPS3-widescreen/blob/main/docs/cps3table.md#5-test-it-in-mame)). In the window: the first is **Advanced**, **Instruction table**, with
"Apply the widescreen patch" and "also write program images" ticked; the second is **Advanced**, **MAME key-0
test**.

![Instruction table: recognized, widescreen ticked, after a run](docs/img/05-instruction-table.png)

![The MAME key-0 test part](docs/img/06-key0-test.png)

Without Darksoft's changes the official program runs on his Custom SH2 UltraBIOS as it is, except Red Earth,
which then stops at "NO CD-ROM DRIVE": add `--ultrabios` to the first command for Red Earth.

Tested with MAME 0.289. 5a, 3rd Strike 990512 and 990608: with SCREEN MODE on NORMAL the set plays a scripted
game picture for picture like the official set (20 of 20 pictures over 12,000 frames each); after SCREEN MODE
was set to WIDE in the service menu the same game runs 495 pixels wide. 5b, 3rd Strike 990512, the two
commands as written and Darksoft's Custom SH2 UltraBIOS: a 1P game of 12,000 frames, 425 million data reads
checked against the table without a fault. The other games were not run through `to-mame` (no official sets of
their patched revisions at hand).

### Job 6: choose the slot of each game, and files for a cps3-nos kit

A Darksoft kit holds eight games, one per bank; here I call a bank a **slot**. This job makes a new pack with
the game you want in each slot. The games come from a Darksoft pack, from your own sets, or both. A game works
in any slot because each slot is a full bank of the same address space.

The result is always a **new pack folder**, which must be new or empty. The pack you start from is only read,
so this job needs no copy of it, and nothing is ever overwritten.

**In the window:**

1. Open the tab **Build a pack**.
2. **Pack to start from (only read):** choose a pack folder, or leave it empty to start with eight empty slots.
   The widescreen pack the CPS3 Widescreen app makes is a good start: its banks already have the patch and the
   fixes.
3. **Your own sets:** press **Add a set...** for each set (.zip) or plain program image you want to use,
   **Add a folder...** for a set kept as a folder or a game folder of a UniCD image, or paste a path into the
   field next to them and press **Add**. Each line says what the tool recognizes the set
   as and whether a widescreen patch fits it. **Remove** takes a set off the list. A merged set that holds
   several revisions of its game gets a **revision** list on its line: pick the one you want (the tool picks
   none for you), and every slot that gets this set gets that revision.
4. For each of **Slot 0** to **Slot 7** pick what goes in: "as the pack has it" ("empty" without a pack), one
   of the pack's banks, or one of your sets. Tick **widescreen** where you want the patch put in; the box can be
   ticked only when a patch fits what you picked (the list says so for a bank, the line of the set for a set).
   On a slot left "as the pack has it" the box patches the pack's own bank of that slot.
5. Leave **Darksoft's changes for his BIOS** and the **sum bytes** ticked, as in job 1. They count for the sets
   and images written.
6. **New pack folder:** a new or empty folder.
7. Press **Show the plan** to read what will be done (nothing is written), then **Make the pack**. The report
   ends with a list of what each bank of the new pack holds.

![Build a pack after a run](docs/img/01-build-a-pack.png)

**As a command.** `bank:K` is bank K of the pack given with `--pack`; anything else is a set or a plain
image of yours. This example moves 3rd Strike into slot 1 and Red Earth into slot 5, puts the widescreen patch
into the moved 3rd Strike, writes your own JoJo's Venture set with widescreen into slot 3, and leaves the other
slots as the pack has them. First without `--write`, to read the plan:

```bash
./cps3table slots --pack "<your pack>" --out "<new pack folder>" --slot 1=bank:5 --slot 5=bank:1 --slot 3=jojo.zip --widescreen 1,3
```

```bash
./cps3table slots --pack "<your pack>" --out "<new pack folder>" --slot 1=bank:5 --slot 5=bank:1 --slot 3=jojo.zip --widescreen 1,3 --write
```

What each kind of source gives:

- **A bank of the pack** is copied as it is: the Standard SH2 program, the Custom SH2 program and the
  graphics, byte for byte.
- **A bank of the pack with widescreen:** the bank is copied, then its Standard SH2 program is taken as it is
  (Darksoft's changes as the pack has them), gets the patch, and both program files are written again, the
  Custom SH2 one with this tool's table. `--widescreen N` for a slot not given with `--slot` does this to the
  pack's own bank N, in its own slot.
- **A set of yours** is written as in job 1: with Darksoft's changes for his BIOS and the sum bytes, and with
  the patch when you asked for it.

**The newest 3rd Strike in slot 5, the tournament one in slot 6.** In the widescreen pack the CPS3 Widescreen app makes bank 5 is
990512 with Darksoft's Makoto fix and bank 6 is 990608, both with the patch, so swapping the two does it:

```bash
./cps3table slots --pack "<your pack>" --out "<new pack folder>" --slot 5=bank:6 --slot 6=bank:5 --write
```

A pack that has no 990512 bank left takes it from your official set instead (his changes for his BIOS put the
fix in): `--slot 6=sfiii3nr1.zip --widescreen 6`.

A slot named in `--makoto-fix N,N|all` gets the fix where his changes do not put it in already (a 990512 bank of
a pack without it, or a set with `--no-ultrabios`), in the same way as `--widescreen`.

To see what a pack holds (it only reads the pack):

```bash
./cps3table pack-list "<pack folder>"
```

**Files for a cps3-nos kit.** [cps3-nos](https://github.com/herzmx/cps3-nos) is another eight-game SIMM set. It
is written with the files `NOS10` to `NOS60`, which hold the same eight games in another byte order. The tool
writes them from any Darksoft pack; in the window that is the tick **also write the cps3-nos files (NOS10 to
NOS60) into** on the tab **Build a pack**, or the tab **cps3-nos** (pack folder, output folder, **Write the NOS
files**).

```bash
./cps3table to-nos "<pack folder>" --out "<folder for the NOS files>"
```

or, in the same run that makes the pack, add `--nos "<folder for the NOS files>"` to the `slots` command.

It writes `NOS10_Standard` and `NOS20_Standard`, `NOS10_Custom` and `NOS20_Custom` (the two program SIMMs,
64 MB each), and `NOS30` to `NOS60` (the graphics SIMMs, 128 MB each). Of the program files you write the
Standard pair or the Custom pair, by the CPU of the cartridge, as with a Darksoft pack. A folder that holds one
of these files already is refused: nothing is overwritten. How the files get onto the kit is in that project's
README.

Tested: the run of the example above with `--widescreen 1,3,4` (so the pack's own bank 4 is patched as well)
and `--nos`, on the 2021-01-09 pack, and a second one on a pack with two
files of graphics SIMM 5 (as the 2021-04-02 pack has; each file then gives its own NOS file, `NOS50_MakotoFIX`
and `NOS50_reTHIRD`). In both, this program and the Python tool made the same new pack and the same NOS files,
byte for byte, and the window made the same files as the command. What the Python tool's results were checked
against is in the [guide, job 6](https://github.com/djanice1980/CPS3-widescreen/blob/main/docs/cps3table.md): the NOS files were checked against the cps3-nos project's own
converter. **The NOS files have NOT been run on such a kit, and nothing of this job has run on a real board.**


### A game from one of Darksoft's UniCD images

`identify`, `to-darksoft` and `slots` (and **Build a pack** in the window, with **Add a folder...**) also take a
game folder of one of Darksoft's UniCD images as the source. Unpack the image first: on Windows 10 and 11 a
double click on the `.iso` opens it as a drive; on Linux most file managers open or mount an `.iso`, and
`bsdtar -xf <image>.iso -C <new folder>` unpacks one (bsdtar is part of libarchive, which most distributions
install).

| Folder in the image | Game |
|---|---|
| `NG` | New Generation |
| `WZ` | Warzard |
| the top folder itself | 2nd Impact |
| `JO` | JoJo's Venture |
| `JB` | JoJo's Bizarre Adventure (HFTF) |
| `S1` | 3rd Strike 990512 |
| `S2` | 3rd Strike 990608 (in the "4th Strike" image: 4rd Strike) |

What I found by comparing the seven images I have with the 2021-04-02 UltraSIMM pack:

- The programs of the **"standard SH2"** images are the pack's Standard SH2 banks: plain programs with Darksoft's
  changes in them. The "Unmodified" images match the pack byte for byte except his two later fixes: `WZ` lacks
  the Warzard fix and `S1` the Makoto fix. `S1` of "Unmodified_MakotoFix" has the Makoto fix and is the pack's
  bank 5 to the byte. The images without "Unmodified" in the name differ from those by 4 to 15 bytes per game.
- The programs of the **"custom SH2"** images are the pack's Custom SH2 banks. The tool does not take those: use
  the same game from the "standard SH2" image, which holds the same program plain. The Custom form is made from
  it.
- The graphics files are the SIMMs' contents; a game's chips come out the same as its MAME set's, apart from
  Darksoft's sum bytes.

With Darksoft's changes on (the default), a `WZ` folder gets the Warzard fix and an `S1` folder the Makoto fix when
they lack them. The tool says which game a folder is by a title text in the program; `--game` overrides it.

Tested: slot 6 of a pack written from `S1` of "standard_SH2_V4_Unmodified_MakotoFix" with the widescreen patch is
byte for byte the slot written from the pack's own bank 5, in all 13 files. Nothing made from a UniCD folder has
run on a board.

## The window

Start the program with no arguments:

    ./cps3table

The work runs in the background; the report pane at the bottom shows the same lines the command line prints, and
an error is a line there too. The Run button is off while a job runs. "About / how it works" (top right) explains
the rest.

The window has four tabs. The first three are for the jobs most people come for; **Advanced** holds the tools
for people who make or check Custom SH2 program files, each part with a line in italics that says who it is for.

**Build a pack**: a new pack, slot by slot (see `slots` and `pack-list` below, and
[job 6](#job-6-choose-the-slot-of-each-game-and-files-for-a-cps3-nos-kit)).

- Pack to start from (only read): optional. With one, the window reads it (as `pack-list` does) and the lists of
  the slots hold its eight banks; without one, slots that are not filled stay empty.
- Your own sets: the sets (.zip) and plain images you add, each with what the tool recognizes it as and whether
  a widescreen patch fits, and a Remove button. "Add a set..." opens the file chooser; a path typed or pasted
  into the field is added with "Add". A merged set with several revisions has a list "revision:" ("choose
  one" until you pick one; the chips with no revision in their names are one of the entries when the set has
  them), and the revision picked is passed as `--rev N=TEXT` for each slot that gets that set.
- Slot 0 to Slot 7: a list with "as the pack has it" (or "empty"), the pack's banks ("bank K: ..." in the words
  of `pack-list`) and your sets; and the box "widescreen", which can be ticked only when a patch fits what the
  slot gets and is cleared when it no longer does. On "as the pack has it" it is the pack's own bank of that slot
  that gets the patch (`--widescreen N` without `--slot N`).
- "Darksoft's changes for his BIOS (region from his menu, cart ID, Red Earth's CD check)" and "sum bytes for the
  test menu's SIMM check", both on when the program starts, for the sets and images written.
- New pack folder: must be new or empty. "also write the cps3-nos files (NOS10 to NOS60) into": a folder for
  them.
- "Show the plan" is the dry run; "Make the pack" makes the new folder. There is no write box here: the result
  is always a new folder and nothing is overwritten.

**MAME / MiSTer**: the widescreen game for MAME, for the MiSTer, or both (see `to-mame` below and jobs 4 and 5).
The widescreen patch is always applied here, and Darksoft's changes for his BIOS are not made (from a pack they
are taken out): the region is read from the BIOS, as in the official game.

- Take the game from: "a MAME set" or "a bank of a Darksoft pack".
- With a set: the set (the window says what it is and whether a patch fits, as in the other tabs), revision and
  game.
- With a pack: the pack folder (only read), the bank (the list says what each bank holds, in the words of
  `pack-list`), and, when the pack has several SIMM 5 files, the list "SIMM 5 file": "whichever" (the run stops
  when they differ in the bank) or one of them.
- Set with the BIOS chip: a set of yours to take the game's NO CD BIOS chip from. Empty for a set that holds the
  chip. A pack has none, so with a pack it is needed for MiSTer and for New Generation.
- Output folder, and Write: "MAME", "MiSTer" or "both" (`--format`). Run is off while a pack is chosen with
  MiSTer and no BIOS set.

**cps3-nos**: the files of a cps3-nos kit from a pack (see `to-nos` below): a pack folder, an output folder, and
"Write the NOS files". Build a pack can write them too, for the new pack it makes.

**Advanced**, six parts:

- **Instruction table**: the table of an official game, from a MAME set (see `table`).
  - Set: a MAME set that holds the SIMM contents (a NO CD set, or a merged set), as a .zip or a folder.
  - Revision: only when the set holds several revisions; a part of the name is enough (`990608`).
  - Game: taken from the chip names unless you choose one.
  - Below the set field the window says what the set is, as soon as one is chosen and again when the revision,
    the game or the Darksoft box changes: the "recognized: ..." line and the "widescreen patch: ..." line(s) of
    `identify` (see below).
  - Apply the widescreen patch: can be ticked only when a patch fits the loaded program (the line above it says
    whether one does, and why not); off at the start and again whenever the set changes. See `--widescreen`.
  - Darksoft's changes for his BIOS: see `--ultrabios` below.
  - also write program images: `<name>-standard.bin` and `<name>-custom.bin`.
  - Output folder: empty means the folder the set is in.
- **Convert a program file**: one raw program image (the bytes from 06000000 on as the CPU sees them, 8 or 16
  MB; not a MAME set) from one form to the other (see `convert`).
  - Direction: "Standard to Custom" (the image is plain) or "Custom to Standard" (the image is in key-0 form).
  - Entry addresses, Code ranges, Data ranges: optional hints, hex, one per line (see `--entry`, `--code`,
    `--data`).
  - Output folder: empty means the folder the image is in.
- **Check**: compares a Custom SH2 program with its Standard SH2 twin and reports where the two disagree with the
  analysis (see `check`). Writes nothing. "Compare": "one bank of a Darksoft pack (both of its program files)"
  (pack folder and bank) or "two program files" (a Standard and a Custom image of 8 or 16 MB). A file of another
  size is refused; a 32 MB file of a pack gets a note to use the pack and bank instead.
- **Edit a pack in place**: two parts, each with its own Run button (see `to-darksoft` and `copy-bank`). **Both
  change the files of a pack in place: work on a copy of your pack.** Build a pack does these jobs too, and
  writes a new folder instead.
  - Set or program into a bank: source (a set as a file or folder, or a plain program image), pack folder,
    bank, game, revision, graphics set, SIMM 5 variant, the boxes "Darksoft's changes for his BIOS (region
    from his menu, cart ID, Red Earth's CD check)" and "sum bytes for the test menu's SIMM check" (both on when
    the program starts), "leave the bank's graphics as they are", the three hint fields, and the box "really
    write into the pack (it must be a copy)". The write box is off when the program starts and is cleared again
    every time Run is pressed with it ticked; with it off the run is a dry run that reports everything and
    writes nothing. Below the source field: what the program is and the box "Apply the widescreen patch", as
    in Instruction table. SIMM 1's sum byte is a choice: "as the SIMM check expects" (the default) or
    "Darksoft's own byte" (`--simm1 darksoft`).
  - Copy a bank from another pack: source pack folder, bank (0 to 7, or "all eight banks", which makes the
    target a copy of the source pack), target pack (a copy), target bank (the same number unless you choose
    one; not with all eight), SIMM 5 variant and Target's SIMM 5 variant (`--gfx-variant`, `--to-gfx-variant`:
    which SIMM 5 file, when a pack has several; the target's is the source's unless you write another), "copy
    the two program files only", and its own write box, which works as the one above. The source pack is only
    read.
- **Take a bank apart**: pack folder, bank 0 to 7, game (or none: only the two program images), SIMM 5 variant,
  output folder (see `from-darksoft`). It only reads the pack. For the widescreen game in MAME use the tab MAME /
  MiSTer instead.
- **MAME key-0 test**: a test folder for MAME's dead-cart machine (see `mame`): a Custom image, its table .json,
  a key-0 BIOS file, an optional graphics set and a new output folder.

## The command line

With arguments the program is the command line, with the commands and options of the Python tool:

    cps3table identify <set or plain image> [--game NAME] [--rev TEXT] [--ultrabios]
    cps3table table <set> [--game NAME] [--rev TEXT] [--out DIR] [--images] [--ultrabios] [--widescreen]
    cps3table convert <image> --to custom|standard [--out DIR] [--name NAME]
    cps3table mame <Custom image> --table <name>-table.json --bios <key-0 BIOS> [--gfx SET] --out DIR
    cps3table from-darksoft <pack dir> --bank N --out DIR [--game NAME] [--gfx-variant S]
    cps3table to-darksoft <set or plain image> --pack <pack dir> --bank N [--widescreen] [--write]
    cps3table copy-bank <pack dir> --pack <other pack dir> --bank N|all [--to-bank M] [--gfx-variant S]
                        [--to-gfx-variant S] [--write]
    cps3table pack-list <pack dir>
    cps3table slots --out <new pack dir> [--pack <pack dir>] --slot N=SOURCE ... [--widescreen N,N|all]
                    [--nos DIR] [--write]
    cps3table to-nos <pack dir> --out DIR
    cps3table to-mame <set or pack dir> --out DIR [--bank N] [--gfx-variant S] [--format mame|mister|both]
                      [--mister] [--bios SET]
    cps3table check <Standard image> <Custom image> [--list N]
    cps3table check --pack <Darksoft pack dir> --bank <0-7> [--list N]
    cps3table --help

Examples (`cps3table` stands for the program as you start it on your system, see [Download](#download)):

    # the table of 3rd Strike from a NO CD set, with both program images, into the folder out/
    cps3table table sfiii3nr1.zip --out out --images

    # what is this set, and does a widescreen patch fit it? (writes nothing)
    cps3table identify sfiii3nr1.zip

    # the widescreen game: table and images of 3rd Strike with the widescreen patch in
    cps3table table sfiii3nr1.zip --widescreen --out out --images

    # a merged set that holds several revisions: say which
    cps3table table sfiii3.zip --rev 990608 --out out

    # Red Earth as it sits in a bank of Darksoft's pack (his changes for his BIOS made first)
    cps3table table redearth.zip --ultrabios --out out --images

    # a patched plain program to Custom SH2 form (writes out/mygame-custom.bin and the table)
    cps3table convert mygame.bin --to custom --out out

    # the same with hints
    cps3table convert mygame.bin --to custom --out out --entry 0600F1B2 --code 0611C8C0-0611C8C7 --data 06001660-06001660

    # a Custom SH2 image back to the plain program
    cps3table convert mygame-custom.bin --to standard --out out

    # does this Custom image agree with its Standard one?
    cps3table check mygame-standard.bin mygame-custom.bin

    # a MAME folder that runs a Custom image the way a dead security cart does, with the audit script
    cps3table mame out/mygame-custom.bin --table out/mygame-table.json --bios key0-bios.u2 --gfx sfiii2n.zip --out mamedir

    # bank 5 of a Darksoft pack as two program images and as MAME chips for 3rd Strike (only reads the pack)
    cps3table from-darksoft "Darksoft pack" --bank 5 --game sfiii3 --out bank5

    # JoJo's Venture into bank 7 of a COPY of the pack: first the dry run, then for real
    cp -r "Darksoft pack" "pack copy"
    cps3table to-darksoft jojo.zip --pack "pack copy" --bank 7
    cps3table to-darksoft jojo.zip --pack "pack copy" --bank 7 --write

    # a plain program of your own into bank 0, the bank's graphics left as they are
    cps3table to-darksoft mygame.bin --pack "pack copy" --bank 0 --no-gfx --write

    # widescreen 3rd Strike into bank 5 of the copy
    cps3table to-darksoft sfiii3nr1.zip --pack "pack copy" --bank 5 --widescreen --write

    # Darksoft's own bank 5 back into the copy, from the untouched pack
    cps3table copy-bank "Darksoft pack" --pack "pack copy" --bank 5 --write

    # all eight banks: the copy is Darksoft's pack again
    cps3table copy-bank "Darksoft pack" --pack "pack copy" --bank all --write

    # what does each bank of a pack hold? (only reads the pack)
    cps3table pack-list "Darksoft pack"

    # a new pack: 3rd Strike moved into slot 1 with widescreen, a set of yours into slot 3; first the plan
    cps3table slots --pack "Darksoft pack" --out "new pack" --slot 1=bank:5 --slot 3=jojo.zip --widescreen 1,3
    cps3table slots --pack "Darksoft pack" --out "new pack" --slot 1=bank:5 --slot 3=jojo.zip --widescreen 1,3 --write

    # the files of a cps3-nos kit from a pack
    cps3table to-nos "new pack" --out nos

    # widescreen 3rd Strike as a MAME set (out/mame/sfiii3nr1.zip) and as MiSTer files (out/mister/)
    cps3table to-mame sfiii3nr1.zip --out out --format both

    # the same from bank 5 of a Darksoft pack (his changes taken out), the BIOS chip from your set
    cps3table to-mame "Darksoft pack" --bank 5 --bios sfiii3nr1.zip --out out --format both

### identify

Says what a set (or a plain program image) is, and writes nothing: the game, the revision when the program is one
of the official ones known by checksum, Darksoft's changes that would be made (with `--ultrabios`), and whether
one of the CPS-3 widescreen project's patches fits it. `table` and `to-darksoft` print the same lines before they
start.

- `--game NAME`, `--rev TEXT`, `--ultrabios`: as for `table`
- `--patches DIR`: read the patch files from a folder (default: the ones built into the program)

### table

`<set>` is a MAME set that holds the SIMM contents (a NO CD set, or a merged set), as a .zip or a folder: the
program chips `<name>-simm1.0 .. simm1.3` and, where the game has them, `<name>-simm2.0 .. simm2.3`. Names with a
revision in them, as in `sfiii3(__990608)-simm1.0`, are understood; `--rev` picks one when a set holds several.
The game is taken from the chip names (`--game` overrides):

| name       | game              | how the dump is stored |
|------------|-------------------|------------------------|
| `sfiii2`   | 2nd Impact        | for key 0: instructions XORed, data plain. The dump holds the split itself, and the tool follows it the way the cart does (a halfword is decoded when it is followed as an instruction, read as stored when it is data). |
| `sfiii`    | New Generation    | whole XORed with the game's key (instructions and data alike): the dump gives the true program and nothing about the split. The program is decrypted and analyzed: every reference is followed (reset vectors, branches, calls, pointers to code, switch tables), then the stretches of the code area nothing refers to are tried from their start. |
| `sfiii3`   | 3rd Strike        | as New Generation |
| `jojo`     | JoJo's Venture    | as New Generation |
| `jojoba`   | JoJo HFTF         | as New Generation |
| `redearth` | Red Earth/Warzard | as New Generation (`warzard` is the same) |

It prints what it found and writes, into `--out` (default: the current folder):

- `<name>-table.json`: the table as runs, with the SHA-256 of the plain program it describes
- `<name>-table.bin`: the same as a bitmap: one bit per halfword from 06000000 on, most significant bit first, so
  one byte of the table covers 16 bytes of program (1 = instruction)

and with `--images` also the program itself, 16-bit big-endian as the CPU sees it (these files hold game data:
keep them to yourself):

- `<name>-standard.bin`: plain, for a board with a standard SH-2
- `<name>-custom.bin`: instructions XORed with the key-0 mask, for a security cart with key 0

`--ultrabios` makes, before the table is built, the changes Darksoft makes to a game for his UltraSIMM kit, read
off his own files: the region is read from the RAM byte his BIOS menu sets (and in 3rd Strike the no-CD flag from
its RAM byte), the cart ID becomes CAP-33S-1, and for Red Earth 961121 the CD-drive check is taken out (without
that its official program stops at "NO CD-ROM DRIVE" on his BIOS), and so is the call that sends a command to the
CD drive (his Warzard fix of the 2021-04-02 pack). So table and images are those of the program
as it sits in a bank of his pack. It is on by default in `to-darksoft`.

`--widescreen` applies the CPS-3 widescreen project's patch before the table is built (in `table` and in
`to-darksoft`), so the table, the images and the bank are those of the widescreen game. A patch fits when the
program holds, at every place the patch changes, exactly the bytes the patch was made against; that is checked
first, and nothing is written when it does not. The patches are built into the program (`--patches DIR` for
files in a folder); they exist for New Generation 970204, Red Earth / Warzard 961121, JoJo's Venture 981202 and
990128, JoJo HFTF 990913, 990927 and 991015, 3rd Strike 990512 and 990608 (2nd Impact has a wide screen setting of its own
and needs none). The patch says which of its bytes are instructions; those are taken as they are, the rest of it as data, and the game
around it is analyzed as always. Red Earth's patch keeps its code in SIMM 2 (06F00000 on), which the game itself
does not have: its images come out two SIMMs long, and MAME's Red Earth machine, which has one, cannot run them.

`--makoto-fix` (in `table`, `to-darksoft` and `to-mame`) puts in Darksoft's fix of the Ken vs Makoto reset of
3rd Strike 990512 (see "3rd Strike, the Makoto fix and the two revisions" under the common jobs): 0638FC62
000A becomes 000B, and the date the game shows reads 99.05.12. It fits 990512 only; for any other program the
run stops with nothing written. `--ultrabios` puts it in too, as one of his changes.

### convert

For any program, a patched game or software of your own, as a raw image (the bytes from 06000000 on as the CPU
sees them, 8 or 16 MB). A standard SH-2 runs the plain program and needs no table; only the security cart's CPU
does.

- `--to custom`: the image is a plain (Standard SH2) program: its instructions are found, and it is written with
  them XORed with the key-0 mask (`<name>-custom.bin`), with the table
- `--to standard`: the image is in key-0 (Custom SH2) form: it is followed the way the cart reads it, and written
  plain (`<name>-standard.bin`), with the table

Standard to Custom is the direction the analysis was measured on. Custom to Standard is exact for an image that
stores its padding XORed (Capcom's 2nd Impact); for one that stores it plain, a table right in front of a routine
nothing refers to can lose its last halfwords to that routine (4 to 18 halfwords per program in my round trips,
207 for Warzard); the tool says how many such starts it saw, and `--data` keeps a range as data.

Hints, for the rare program the analysis gets wrong (`table` takes them too; each may be given more than once):

- `--entry ADDR`: an address that is code though nothing refers to it
- `--code ADDR-ADDR`: a range (inclusive, hex) to take as instructions whatever the analysis says
- `--data ADDR-ADDR`: a range (inclusive, hex) to take as data whatever the analysis says

### check

Compares a Custom image with its Standard one (two raw files, or one bank of a Darksoft pack): it lists the
instructions the program's own code flow reaches that the Custom image stores plain (a security cart would
execute garbage there) and the halfwords it stores encrypted that are not instructions.

The two raw files must be program images of 8 MB (one SIMM) or 16 MB (two); a file of another size is refused
before anything is read. A file of a Darksoft pack (32 MB: the `SIMM 1-2` files hold half of every word of eight
games) gets a note to give the pack and a bank instead: `--pack DIR --bank N`.

### mame

Makes a folder for MAME's dead-cart machine (`sfiii2n`) from a Custom image, its table and a key-0 BIOS, and an
audit script (`audit.enc`, `audit.bp`, `audit.lua`): run with it, MAME reports every halfword the CPU executed
that the table does not call an instruction (EXEC) and every instruction halfword the program read as data
(READ). The command prints how to start MAME with it. `--out` must be a new or empty folder.

### from-darksoft

`<pack dir>` is the folder of a Darksoft UltraSIMM pack that holds `SIMM 1-2` and `SIMM 3-6`. The command takes
one bank (0 to 7) apart: the Standard and the Custom program as raw images (`bank<N>-standard.bin`,
`bank<N>-custom.bin`, 16 MB each), and with `--game` a folder `<game>/` of MAME chips (the program XORed with that
game's key, the graphics chips of SIMM 3 to 6) that runs as that game's NO CD set once its BIOS chip is added. It
only reads the pack.

- `--game NAME`: make MAME chips for this game's machine and key
- `--gfx-variant S`: which graphics file when the pack has several for a SIMM: the text between "Final" and
  ".bin", for example `_MakotoFIX` (the 2021-04-02 pack has `SIMM5_Final_MakotoFIX.bin` and
  `SIMM5_Final_reTHIRD.bin`)

### to-darksoft

The way back: an official set or a plain program of your own goes into one bank of a pack, as the Standard SH2
program, as the Custom SH2 program (its table is made on the way; the hints apply) and, from a set, with its
graphics chips.

**It changes the pack's files in place, so it only writes with `--write`, and you give it a COPY of your pack.**
Without `--write` it is a dry run: everything is read and analyzed, the report says what would be written, and
nothing is. Only the bytes of the one bank are written; the files are never created, truncated or resized.

Two things are done as Darksoft does them unless you say `--no-ultrabios` or `--no-sums`: his changes to the
program (see `--ultrabios` above), and the sum bytes. The test menu's SIMM check compares the byte sum of each
SIMM with a table in the BIOS (3F E9 DF 8E E1 50 for SIMM 1 to 6); one byte per SIMM is set so the sums fit
(067FEE07 and 06FFEE07 in the program, 1FF703 of the last chip of a graphics SIMM). For SIMM 2 to 6 this gives his
own bytes; SIMM 1 he does not bring to the table's value, this does. Official sets put into the banks that hold
his version of the same program come out byte for byte as his files, that one SIMM 1 byte apart.

With `--simm1 darksoft` that byte is his too: SIMM 1 gets the byte he has there when the program is one of his
own (the tool knows his SIMM 1 files of the 2021-01-09 pack by checksum) and is left alone when it is not. Then
the Standard SH2 file made from an official set is his file. His Custom SH2 files cannot be made again from a
set: they carry his own table, which no analysis gives back (2nd Impact apart, whose official dump is the Custom
form). For those, and for going back to anything of his, use `copy-bank`.

- `--pack DIR`: the folder that holds `SIMM 1-2` and `SIMM 3-6`: a copy
- `--bank N`: 0 to 7
- `--game NAME`, `--rev TEXT`: as for `table`, when the source is a set. With a plain image, `--game` says
  which game's changes to make; without it only the cart ID is looked at
- `--ultrabios` / `--no-ultrabios`: make Darksoft's changes for his BIOS, or not (default: make them; the last
  one given wins)
- `--sums` / `--no-sums`: set the sum bytes, or not (default: set them). With `--no-sums` the SIMM check of the
  test menu shows the changed SIMMs as NG
- `--simm1 table|darksoft`: SIMM 1's sum byte, see above (default: `table`)
- `--widescreen`, `--makoto-fix`, `--patches DIR`: as for `table`
- `--gfx SET`: a set to take the graphics chips from (default: the source set)
- `--no-gfx`: leave the bank's graphics as they are
- `--gfx-variant S`: as for `from-darksoft`
- `--entry`, `--code`, `--data`: the hints
- `--write`: really write into the pack

### copy-bank

Copies one bank of a pack into a bank of another pack as it is: the Standard SH2 program, the Custom SH2 program
and the graphics, byte for byte. With your untouched original pack as the source it puts Darksoft's own version
of a game back into a pack you have changed. The source pack is only read. **Like `to-darksoft` it changes the
files of `--pack` in place and only writes with `--write`**; without it the report says how many bytes differ
and nothing is written.

- `--pack DIR`: the pack to write into: a copy
- `--bank N|all`: the bank to take, 0 to 7, or `all` for all eight banks, each to its own number, which makes
  the pack Darksoft's again (`--to-bank` is then refused); a dry run prints the block of every bank
- `--to-bank M`: the bank to write (default: the same number)
- `--no-gfx`: copy the two program files only
- `--gfx-variant S`, `--to-gfx-variant S`: which graphics file of the source, and of `--pack`, when a pack has
  several for a SIMM
- `--write`: really write into `--pack`

### pack-list

Says what each bank of a pack holds, as far as the tool can tell, one line per bank, and writes nothing:
Darksoft's own files are known by checksum (of the Standard SH2 program's SIMM 1, the sum byte apart), other
programs by the widescreen patch that fits them or is in them, and failing that by the game's title text. "; a
widescreen patch fits" at the end of a line says that `slots --widescreen` can patch that bank.

- `--patches DIR`: as for `table`

### slots

Makes a NEW pack folder with the game of your choice in each of the eight slots (banks). The pack given with
`--pack` is only read: the new folder starts as a copy of it (or, without `--pack`, as eight empty banks), and
each `--slot N=SOURCE` then puts a game into slot N. Without `--write` only the plan is printed. `--out` and
`--nos` must be new or empty folders, not the same one, and `--out` cannot be the pack itself: nothing is ever
overwritten. A game works in any slot because each slot is a full bank of the same address space.

- `--out DIR`: the pack folder to make
- `--pack DIR`: the pack to start from (only read)
- `--slot N=SOURCE`: what goes into slot N (0 to 7); may be given up to eight times, each slot once. SOURCE is
  `bank:K` (bank K of `--pack`: Standard SH2 program, Custom SH2 program and graphics, byte for byte, as
  `copy-bank` does) or a set or plain image of yours (written as `to-darksoft` writes it)
- `--widescreen N,N|all`: the slots to put the widescreen patch into. A slot named here and not with `--slot`
  is the pack's own bank (without `--pack` that is an error). Each slot named must hold a program a patch fits,
  or the run stops before anything is written (a program that has the patch already is let through with a
  note); `all` takes every slot where one fits and names the others. For a bank of the pack its Standard
  program is taken as it is (Darksoft's changes as the pack has them), patched and written again with a table of
  this tool
- `--makoto-fix N,N|all`: the slots to put Darksoft's Makoto fix into, in the same way as `--widescreen`. Each
  slot named must hold 3rd Strike 990512; `all` takes the slots it fits. A set written with his changes gets the
  fix from them, and the plan says so
- `--game N=NAME`: the game of slot N, for a slot given a plain image (or a set with chips this tool does not
  name)
- `--rev N=TEXT`: for a set of slot N that holds several revisions, which one (a part of the revision in its
  chip names, as with `--rev` of `table`; `--rev 3=990608`). Only for a slot given a set or image
- `--no-gfx N,N|all`: the slots given a set or image whose graphics stay as the new pack has them (`all`: every
  such slot; a bank is always copied with its graphics)
- `--ultrabios` / `--no-ultrabios`, `--sums` / `--no-sums`, `--simm1 table|darksoft`: as for `to-darksoft`, for
  the sets and images written
- `--gfx-variant S`: work on this graphics file only, when the pack has several of a SIMM (default: every game's
  graphics go into all of them)
- `--nos DIR`: also write the cps3-nos files of the new pack into DIR (see `to-nos`)
- `--patches DIR`: as for `table`
- `--write`: really make the pack

Everything that can stop the run is checked before the new folder is made: the slots and options, each set
and image (read and recognized, as the plan shows), the patches asked for (judged on the program as it will be
written, so with Darksoft's changes when they are on), and every file of the pack with its size. Should an error
still stop the run after that, the report says the new folder is unfinished: delete it and run again. An error
while the NOS files are written says that only that folder is unfinished: delete it and run `to-nos` on the new
pack, which is complete. The pack you started from is only read in any case.

### to-nos

Writes the files of a [cps3-nos](https://github.com/herzmx/cps3-nos) kit from a Darksoft pack: the same eight
games in the same order, in that kit's byte order. The two program SIMMs are written twice, as `NOS10_Standard`
/ `NOS20_Standard` and as `NOS10_Custom` / `NOS20_Custom` (64 MB each); you write the pair that fits the CPU of
the cartridge. `NOS30` to `NOS60` are the graphics SIMMs (128 MB each); when a pack has several files of one
graphics SIMM, each gives its own NOS file with the same ending (`NOS50_MakotoFIX`). It only reads the pack,
checks every file of it for its size before it writes anything, and refuses a folder that holds one of these
files already. The files follow that project's description and were
checked against its own conversion script; they have not been run on such a kit.

- `--out DIR`: the folder to write the NOS files into

### to-mame

Makes the widescreen game for an emulator of the board with its real key: MAME's ordinary machines and the MiSTer
core. It takes your official set, or one bank of a Darksoft pack, puts the widescreen patch in (it stops when none
fits) and writes the program back encrypted with the game's key, as `<out>/mame/<set>.zip` under MAME's own chip
names, with the graphics and the NO CD BIOS chip of your set. Darksoft's changes are NOT made here: his region
change reads RAM that only his BIOS fills, and these emulators run the official BIOS, so the region stays where
the official game reads it. `--format mister` writes `<out>/mister` instead, with an MRA for Jotego's jtcps3
core and its zip (`_Arcade/_CPS3 Widescreen/<title> (widescreen).mra`, `games/mame/<id>.zip`) and a
`README.txt` that says where they go on the SD card; `--format both` writes both. Not for Red Earth (its patch
needs a second program SIMM that the Red Earth machine lacks) and not for 4rd Strike; 2nd Impact needs no patch,
so there is nothing to make for it either.

**From a pack** (`<pack dir> --bank N`, the folder that holds `SIMM 1-2` and `SIMM 3-6`; it is only read), the
bank's Standard SH2 program is taken and Darksoft's changes for his BIOS are taken out first, so the program is
the official one for the official BIOS: the region and no-CD reads go back to the BIOS, his changes to whole
revision groups go back where every halfword of his is found, the SIMM sum bytes (067FEE07, 06FFEE07) go back to
00 as in every official set I checked, and the cart ID gets the official game code back. That last one matters:
at boot the official BIOS compares the first 8 bytes of the cart ID ("CAP-XXX-", XXX the game code) with its own
and shows "There is not enough memory installed on the PCB" when they differ, and Darksoft writes the 3rd Strike
code (CAP-33S-1) into every bank. The code is read from the BIOS chip of `--bios` when given, else it is the
known one of the game; for New Generation it is not known, so `--bios` is needed. The report lists each change
taken out. The graphics are the bank's, from the pack. Then the patch goes in as for a set; a bank that holds the
patch already is let through.

Before anything is written the tool checks that the chips decrypt back to the patched program; for MiSTer also
that the MRA it wrote assembles to that program and that the BIOS in the stream decrypts. The members of the
zips have a fixed date (1996-12-24 23:32:00) and are in name order. The MRA has not been run on a MiSTer.

- `--out DIR`: the folder to write into
- `--game NAME`, `--rev TEXT`: as for `table`, for a set (refused with a pack: a bank says what it is itself)
- `--bank N`: for a pack, the bank to take (0 to 7); refused for a set
- `--gfx-variant S`: for a pack with several SIMM 5 files that differ in the bank, which one (the text between
  "Final" and ".bin"); when they are the same in the bank it is not needed
- `--bios SET`: a set of yours (.zip or folder) to take the NO CD BIOS chip from, when the source has none (a
  pack never has one). The chip is found by its CRC. Without one the MAME set is written without a BIOS chip,
  and MAME takes it from your own set of the game when both folders are in `-rompath`; the MiSTer files need it
- `--format mame|mister|both`: what to write (default: `mame`)
- `--mister`: the same as `--format both` (with another `--format` it is an error)
- `--makoto-fix`: put in Darksoft's Makoto fix (3rd Strike 990512 only). From a pack bank that has it (his bank
  5) it is kept: it is a fix of the game, not one of his changes for his BIOS
- `--patches DIR`: as for `table`

The report says how to start MAME with the set: give it a nvram folder of its own.

## How sure is the table?

Measured on 2nd Impact, the one game whose official dump holds Capcom's own split: the analysis of the decrypted
program finds exactly the instructions the cart reading finds (448,407; none wrong, none missed). What no analysis
can promise is code that is reached only through an address computed at run time and that also fails to explore
cleanly from its start; and no table is proven until a real board has run the game.

## Checked against the Python tool

`verify.sh` runs this program and the Python tool on the same inputs and compares what they write, one line per
case. It needs the Python tool (Python 3 with numpy) and the game dumps, which are not part of this repository;
the paths are at the top of the script and can be set with environment variables. Everything it writes goes under
`target/verify/`.

    cargo build --release
    ./verify.sh

The script runs one process after the other, each at the lowest CPU and disk priority, so a run with all the
Python references to make takes a good half hour; the references are kept under `target/verify/`, and a later run
takes a few minutes (`./verify.sh fresh` makes them again, which is needed after the Python tool changes).

The cases: `table --images` on six official sets (2nd Impact, 3rd Strike twice, JoJo's Venture, JoJo HFTF, Red
Earth), four of them again with `--ultrabios`, three with `--widescreen`, with and without `--ultrabios`, and the
two JoJo sets (990128 and 990927) with `--widescreen`;
`convert --to custom` on eight plain images and `convert --to standard` on the eight Custom images that gives; one
conversion with hints. In all 35 the table files, the JSON and the images are the same bytes as the Python
tool's, and so is the printed report. The extras compare the report and the exit code of `check`, the folder
`mame` writes, a set given as a folder, what `from-darksoft` writes for two banks, `identify` on every set and on
plain images, a set of JoJo HFTF 991015 (`identify`, `table` with the widescreen patch, `to-mame`), `to-mame` with and without `--mister` (the .mra and README.txt byte for byte, the zips member
by member: names, contents and the fixed date), `to-mame --format mister` and `--format both`, `to-mame` from
banks 3, 4, 5 and 6 of a pack (bank 5 with `--format both` and a BIOS set), a 3rd Strike image and a 3rd Strike
set changed so that no patch fits them, and the errors (among them `to-mame` from a pack without `--bank`, with
`--game`, for banks 0 without a BIOS set, 1 and 2, MiSTer from a pack without a BIOS set, `--bank` for a set,
`--mister` with `--format mister`, and `check` given a file of the wrong size and a file of a pack); and that the
patch files built into the program are the Python tool's.

`to-darksoft` and `copy-bank` are compared on copies: the script copies the pack into `target/verify/` (two
copies for each tool), runs the same steps on both tools' copies (dry runs, runs with `--write` of sets and plain
images with the defaults, without Darksoft's changes and the sum bytes, with `--widescreen`, with `--simm1
darksoft`, and bank copies between the two copies, one bank and all eight) and after every step checks that the copies of the two tools
hold the same bytes; after the first write also that only that one bank differs from the pack. The pack itself is
only read, its files are hashed before and after, and the copies are deleted when the steps pass.

`pack-list`, the plans of `slots` (dry runs with and without a pack, with the pack's own banks patched, with
`--widescreen all`, a merged set with `--rev N=TEXT`) and the errors of `slots` and `to-nos` (a merged set
without `--rev`, `--rev` for a bank) are among the extras. The merged set is made by the script from the 3rd
Strike set: each 990608 program chip is written a second time under the name of 990512, the same bytes; it is
kept under `target/verify/` and deleted at the end of the run. `slots --write` is compared on
results: each tool makes a new pack and its NOS files in a folder of its own under `target/verify/` (banks
moved, the widescreen patch put into a moved bank, into the pack's own bank in its slot and into a set, `--nos`;
and once more from a pack with two files of graphics SIMM 5), the two reports are compared with only the names
of the two folders made the same, every file of both results is hashed and compared, and the folders are deleted
again.

## Layout

    src/lib.rs        the library (no GUI code)
    src/crypt.rs      the CPS-3 address mask
    src/sh2map.rs     the analysis: which halfwords of an SH-2 program are instructions
    src/table.rs      the commands table, convert, check and the files they write
    src/mame.rs       the command mame; src/audit.lua is its audit script
    src/darksoft.rs   one bank of a Darksoft pack (check --pack)
    src/pack.rs       the commands from-darksoft, to-darksoft and copy-bank
    src/slots.rs      the commands pack-list, slots and to-nos
    src/tomame.rs     the command to-mame; src/mister-readme.txt and src/eeprom.txt are its texts
    src/kit.rs        Darksoft's changes to a game for his kit (--ultrabios), the sum bytes of the SIMM check
    src/widescreen.rs recognizing a program, the widescreen patches, the command identify
    patches/          the ten widescreen patch files, built into the program
    src/main.rs       the program: arguments -> src/cli.rs, none -> src/gui.rs
    verify.sh         the comparison with the Python tool

## License

GNU Affero General Public License, version 3 or later (AGPL-3.0-or-later), like the project it comes from. See
`LICENSE`.
