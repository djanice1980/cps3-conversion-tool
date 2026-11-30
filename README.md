# CPS3 Conversion Tool

Converts CPS-3 arcade game programs between the forms they are used in: an official MAME set, a bank of a
Darksoft UltraSIMM pack (for a Standard SH2 board and for a Custom SH2 board), a MAME set, and files for the
MiSTer core. On the way it can put in the widescreen patch of the
[CPS-3 widescreen project](https://github.com/djanice1980/CPS3-widescreen), and it corrects the mistakes found
in the instruction tables of Darksoft's Custom SH2 files. One program with a window (five tabs) and a command
line; the program file is called `cps3table`.

![The window with an official set loaded](docs/img/01-set-recognized.png)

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

Five jobs people ask for, each shown two ways that do the same thing: **in the window**, and **as a command**
of the same program (`./cps3table` followed by words; [Download](#download) says how to write that on your system). Text in
`<angle brackets>` is a placeholder you replace. What happens underneath is explained in the full guide of the
CPS-3 widescreen project, [https://github.com/djanice1980/CPS3-widescreen/blob/main/docs/cps3table.md](https://github.com/djanice1980/CPS3-widescreen/blob/main/docs/cps3table.md); its Python tool
takes the same commands.

**Before any job that touches a Darksoft pack: make a copy of the pack folder and work on the copy.** The pack
folder is the one that holds `SIMM 1-2` and `SIMM 3-6`. Keep the original untouched; job 3 needs it. The tool
writes into the pack you name and nowhere else, and only when you tick "really write" (window) or add `--write`
(command).

What is in which bank of the pack, and what the tool needs for it:

| Bank | Game | Revision | Your MAME NO CD set of that revision | `--game` name | Widescreen patch |
|---|---|---|---|---|---|
| 0 | Street Fighter III: New Generation | 970204 | `sfiiin` or `sfiiina` | `sfiii` | yes |
| 1 | Warzard / Red Earth | 961121 | `redearthn` | `redearth` | yes |
| 2 | Street Fighter III: 2nd Impact | 970930 | `sfiii2n` | `sfiii2` | not needed (the game has its own setting) |
| 3 | JoJo's Venture | 981202 | `jojonr2` | `jojo` | yes |
| 4 | JoJo's Bizarre Adventure (HFTF) | 990913 | `jojobanr2` | `jojoba` | yes |
| 5 | Street Fighter III: 3rd Strike | 990512 | `sfiii3nr1` | `sfiii3` | yes |
| 6 | 3rd Strike, Makoto Fix | 990608 | `sfiii3n` (program only) | `sfiii3` | yes |
| 7 | 4rd Strike (a hack) | based on 990608 | none | `sfiii3` | yes |

A widescreen patch fits one revision only. If your set is another revision, the tool says "none fits" and
writes nothing; use the bank's own program instead (job 1, "without an official set").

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

**One game, in the window:**

1. Open the tab **Darksoft pack** and go to its part **Set or program into a bank**.
2. **Source:** choose your set of the game (the `.zip`). Below the field the tool says what it recognized and
   whether a widescreen patch fits.
3. Tick **Apply the widescreen patch**.
4. **Pack folder (a copy):** choose the copy of your pack. **Bank:** the game's bank from the table above.
5. Leave **Darksoft's changes for his BIOS** ticked. That is what makes the game take its region from the
   UltraBIOS menu.
6. Leave **sum bytes for the test menu's SIMM check** ticked, and **SIMM 1's sum byte** on "as the SIMM check
   expects".
7. Tick **really write into the pack (it must be a copy)** and press **Run and write into the pack**. The
   report at the bottom ends with "bank N of ... written".

![The Darksoft pack tab after a run](docs/img/02-pack-widescreen.png)

**One game, as a command:**

```bash
./cps3table to-darksoft <your set>.zip --pack "<copy of the pack>" --bank <bank> --widescreen --write
```

For bank 6 add `--no-gfx`, so the bank keeps Makoto Fix's own graphics.

**Without an official set**, take the program out of the pack itself and put it back patched. Two commands per
bank; the `--game` name is in the table:

```bash
./cps3table from-darksoft "<original pack>" --bank <bank> --out banks
```

```bash
./cps3table to-darksoft banks/bank<bank>-standard.bin --game <name> --pack "<copy of the pack>" --bank <bank> --widescreen --no-gfx --write
```

In the window: the first is the part **Bank to MAME set** of the Darksoft pack tab, the second is the same
steps as above with `banks/bank<bank>-standard.bin` as the **Source**, the game picked under **Game**, and
**leave the bank's graphics as they are** ticked.

**Bank 2, 2nd Impact,** gets no widescreen patch, but its Standard SH2 file has a fix (348 instructions that
Darksoft's file still holds encrypted). From your official set:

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

**In the window:** tab **Darksoft pack**, part **Copy a bank from another pack** (scroll down). **Source pack
folder:** your untouched original. **Target pack (a copy):** the pack you changed. **Bank:** "all eight banks"
(or just one). Press Run once with the write box unticked: the report says for every bank how many bytes
differ. Then tick **really write into the target pack** and press Run again.

![Copying all eight banks back, dry run](docs/img/03-copy-bank.png)

**As a command:**

```bash
./cps3table copy-bank "<original pack>" --pack "<the pack you changed>" --bank all --write
```

Without `--write` it only reports. `--bank 5` instead of `--bank all` puts back one game. Afterwards a second
run without `--write` says "the bank holds it already" for every part: the pack is his again, byte for byte.
[Section 9](https://github.com/djanice1980/CPS3-widescreen/blob/main/docs/cps3table.md#9-darksofts-own-versions-going-back-to-them-and-making-them-again) has more, including how to
make his Standard SH2 file from an official set.

Tested: after `--bank all --write` from the stock pack into a pack with rewritten banks, all eight banks of
both program kinds and all four graphics SIMMs were identical to the stock pack.

### Job 4: MiSTer files, widescreen, without the UltraBIOS region change

A MiSTer runs the game with the official BIOS, and Darksoft's region change reads memory that only his BIOS
fills. So this job starts from your official set and does not make his changes: the region stays where the
official game reads it, and the core's "BIOS region" setting works as for the unpatched game. (Jotego's jtcps3
core decrypts the program with the game's key, as MAME does, so it takes neither the Standard nor the Custom
file of a pack, but the set in its original encrypted form. The tool writes that.)

**In the window:** tab **MAME / MiSTer**, first part. **Set:** your set of the game. **Output folder:** any
new folder. Tick **also write the MiSTer files**. Press **Run**.

![The MAME / MiSTer tab after a run](docs/img/04-mame-mister.png)

**As a command:**

```bash
./cps3table to-mame <your set>.zip --out <folder> --mister
```

In `<folder>/mister` you get `_Arcade/_CPS3 Widescreen/<game> (widescreen).mra`, `games/mame/<name>.zip` and a
`README.txt`. Copy the two folders to the root of the MiSTer's SD card (`/media/fat`). The jtcps3 core must
already be installed, and while it is in beta it needs `jtbeta.zip` in `games/mame`, as Jotego's own CPS3 MRAs
do. Then set SCREEN MODE to WIDE in the game's service menu.

- The set must hold the game's NO CD BIOS chip. If the tool says it found none, name another set of yours
  that has it: `--bios <that set>.zip` (window: **Set with the BIOS chip**).
- It works for New Generation, JoJo's Venture 981202 and 990128, JoJo HFTF 990913, 990927 and 991015, and 3rd Strike
  990512 and 990608. Not for Red Earth (its patch needs a second program SIMM, which the Red Earth machine does not have) and not for
  4rd Strike (not an official set). For those two, the CPS3 Widescreen app makes MiSTer files from a Darksoft
  pack ([README, "MiSTer"](https://github.com/djanice1980/CPS3-widescreen#mister)); they carry Darksoft's region change.

Tested as far as it can be without a MiSTer: the tool assembles the MRA the way MiSTer does and checks that
the result decrypts to the patched program and a valid BIOS, and the zip holds the same chips as the MAME set
of job 5a, which was run. It has not been run on a MiSTer.

### Job 5: MAME, widescreen, without the UltraBIOS region change

MAME can run a CPS-3 game two ways, and "Custom SH2" can mean either. Pick the one you want.

**5a. The normal MAME set** (MAME's machine for the game, with its real key: this is what plays the game).
Same run as job 4, without the MiSTer box:

```bash
./cps3table to-mame <your set>.zip --out <folder>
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
([section 5](https://github.com/djanice1980/CPS3-widescreen/blob/main/docs/cps3table.md#5-test-it-in-mame)). In the window: the first is the tab **From an official set** with "Apply
the widescreen patch" and "also write program images" ticked; the second is the second part of the tab
**MAME / MiSTer**.

![From an official set: recognized, widescreen ticked](docs/img/01-set-recognized.png)

![The key-0 test folder part](docs/img/05-key0-test.png)

Without Darksoft's changes the official program runs on his Custom SH2 UltraBIOS as it is, except Red Earth,
which then stops at "NO CD-ROM DRIVE": add `--ultrabios` to the first command for Red Earth.

Tested with MAME 0.289. 5a, 3rd Strike 990512 and 990608: with SCREEN MODE on NORMAL the set plays a scripted
game picture for picture like the official set (20 of 20 pictures over 12,000 frames each); after SCREEN MODE
was set to WIDE in the service menu the same game runs 495 pixels wide. 5b, 3rd Strike 990512, the two
commands as written and Darksoft's Custom SH2 UltraBIOS: a 1P game of 12,000 frames, 425 million data reads
checked against the table without a fault. The other games were not run through `to-mame` (no official sets of
their patched revisions at hand).


## The window

Start the program with no arguments:

    ./cps3table

The work runs in the background; the report pane at the bottom shows the same lines the command line prints, and
an error is a line there too. The Run button is off while a job runs. "About / how it works" (top right) explains
the rest.

**From an official set**: makes the table of an official game.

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

**Convert**: a raw program image (the bytes from 06000000 on as the CPU sees them, 8 or 16 MB) from one form to
the other.

- Direction: Standard → Custom (the image is plain) or Custom → Standard (the image is in key-0 form).
- Entry addresses, Code ranges, Data ranges: optional hints, hex, one per line (see `--entry`, `--code`, `--data`).
- Output folder: empty means the folder the image is in.

**Check**: a Standard image and its Custom image; reports where the two disagree with the analysis. Writes nothing.

**Darksoft pack**: three parts, each with its own Run button (see `from-darksoft`, `to-darksoft` and `copy-bank`
below).

- Bank to MAME set: pack folder, bank 0 to 7, game (or none: only the two program images), SIMM 5 variant, output
  folder. It only reads the pack.
- Set or program into a bank: source (a set as a file or folder, or a plain program image), pack folder, bank,
  game, revision, graphics set, SIMM 5 variant, the boxes "Darksoft's changes for his BIOS (region from his
  menu, cart ID, Red Earth's CD check)" and "sum bytes for the test menu's SIMM check" (both on when the program
  starts), "leave the bank's graphics as they are", the three hint fields, and the box "really write into the
  pack (it must be a copy)". **This part changes the pack's files in place: work on a copy of your pack.** The
  write box is off when the program starts and is cleared again after every run that wrote; with it off the run
  is a dry run that reports everything and writes nothing. Below the source field: what the program is and the
  box "Apply the widescreen patch", as in the first tab. SIMM 1's sum byte is a choice: "as the SIMM check
  expects" (the default) or "Darksoft's own byte" (`--simm1 darksoft`).
- Copy a bank from another pack: source pack folder, bank (0 to 7, or "all eight banks", which makes the target
  a copy of the source pack), target pack (a copy), target bank (the same number unless you choose one; not
  with all eight), "copy the two program files only", and its own write box, off at the start. **It
  changes the target pack's files in place**; the source pack is only read.

**MAME / MiSTer**: two parts, each with its own Run button (see `to-mame` and `mame` below).

- The widescreen game for MAME and MiSTer: your official set (the window says what it is and whether a patch
  fits, as in the other tabs), revision, game, an optional set to take the NO CD BIOS chip from, output folder,
  and "also write the MiSTer files". The widescreen patch is always applied here and Darksoft's changes are not
  made: the region is read from the BIOS, as in the official game.
- Test folder for MAME's key-0 machine (Custom SH2): a Custom image, its table .json, a key-0 BIOS file, an
  optional graphics set and a new output folder.

## The command line

With arguments the program is the command line, with the commands and options of the Python tool:

    cps3table identify <set or plain image> [--game NAME] [--rev TEXT] [--ultrabios]
    cps3table table <set> [--game NAME] [--rev TEXT] [--out DIR] [--images] [--ultrabios] [--widescreen]
    cps3table convert <image> --to custom|standard [--out DIR] [--name NAME]
    cps3table mame <Custom image> --table <name>-table.json --bios <key-0 BIOS> [--gfx SET] --out DIR
    cps3table from-darksoft <pack dir> --bank N --out DIR [--game NAME] [--gfx-variant S]
    cps3table to-darksoft <set or plain image> --pack <pack dir> --bank N [--widescreen] [--write]
    cps3table copy-bank <pack dir> --pack <other pack dir> --bank N|all [--to-bank M] [--write]
    cps3table to-mame <set> --out DIR [--mister] [--bios SET]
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

    # widescreen 3rd Strike as a MAME set (out/mame/sfiii3nr1.zip) and as MiSTer files (out/mister/)
    cps3table to-mame sfiii3nr1.zip --out out --mister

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
that its official program stops at "NO CD-ROM DRIVE" on his BIOS). So table and images are those of the program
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
- `--widescreen`, `--patches DIR`: as for `table`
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

### to-mame

Makes the widescreen game for an emulator of the board with its real key: MAME's ordinary machines and the MiSTer
core. It takes your official set, puts the widescreen patch in (it stops when none fits) and writes the program
back encrypted with the game's key, as `<out>/mame/<set>.zip` under MAME's own chip names, with the graphics and
the NO CD BIOS chip of your set. Darksoft's changes are NOT made here: his region change reads RAM that only his
BIOS fills, and these emulators run the official BIOS, so the region stays where the official game reads it.
`--mister` also writes `<out>/mister` with an MRA for Jotego's jtcps3 core and its zip
(`_Arcade/_CPS3 Widescreen/<title> (widescreen).mra`, `games/mame/<id>.zip`) and a `README.txt` that says where
they go on the SD card. Not for Red Earth (its patch needs a second program SIMM that the Red Earth machine
lacks) and not for 4rd Strike; 2nd Impact needs no patch, so there is nothing to make for it either.

Before anything is written the tool checks that the chips decrypt back to the patched program; for MiSTer also
that the MRA it wrote assembles to that program and that the BIOS in the stream decrypts. The members of the
zips have a fixed date (1996-12-24 23:32:00) and are in name order. The MRA has not been run on a MiSTer.

- `--out DIR`: the folder to write into
- `--game NAME`, `--rev TEXT`: as for `table`
- `--bios SET`: a set of yours (.zip or folder) to take the NO CD BIOS chip from, when the source has none. The
  chip is found by its CRC. Without one the MAME set is written without a BIOS chip; the MiSTer files need it
- `--mister`: also write the MiSTer files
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
by member: names, contents and the fixed date), a 3rd Strike image and a 3rd Strike set changed so that no patch
fits them, and the errors; and that the patch files built into the program are the Python tool's.

`to-darksoft` and `copy-bank` are compared on copies: the script copies the pack into `target/verify/` (two
copies for each tool), runs the same steps on both tools' copies (dry runs, runs with `--write` of sets and plain
images with the defaults, without Darksoft's changes and the sum bytes, with `--widescreen`, with `--simm1
darksoft`, and bank copies between the two copies, one bank and all eight) and after every step checks that the copies of the two tools
hold the same bytes; after the first write also that only that one bank differs from the pack. The pack itself is
only read, its files are hashed before and after, and the copies are deleted when the steps pass.

## Layout

    src/lib.rs        the library (no GUI code)
    src/crypt.rs      the CPS-3 address mask
    src/sh2map.rs     the analysis: which halfwords of an SH-2 program are instructions
    src/table.rs      the commands table, convert, check and the files they write
    src/mame.rs       the command mame; src/audit.lua is its audit script
    src/darksoft.rs   one bank of a Darksoft pack (check --pack)
    src/pack.rs       the commands from-darksoft, to-darksoft and copy-bank
    src/tomame.rs     the command to-mame; src/mister-readme.txt and src/eeprom.txt are its texts
    src/kit.rs        Darksoft's changes to a game for his kit (--ultrabios), the sum bytes of the SIMM check
    src/widescreen.rs recognizing a program, the widescreen patches, the command identify
    patches/          the ten widescreen patch files, built into the program
    src/main.rs       the program: arguments -> src/cli.rs, none -> src/gui.rs
    verify.sh         the comparison with the Python tool

## License

GNU Affero General Public License, version 3 or later (AGPL-3.0-or-later), like the project it comes from. See
`LICENSE`.
