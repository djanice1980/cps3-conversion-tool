//! The command line: the same commands and options as the Python tool.

use cps3table::mame::{MameArgs, cmd_mame};
use cps3table::pack::{
    CopyBankArgs, FromDarksoftArgs, ToDarksoftArgs, cmd_copy_bank, cmd_from_darksoft, cmd_to_darksoft,
};
use cps3table::slots::{PackListArgs, SlotsArgs, ToNosArgs, cmd_pack_list, cmd_slots, cmd_to_nos};
use cps3table::table::{CheckArgs, ConvertArgs, GAMES, TableArgs, cmd_check, cmd_convert, cmd_table};
use cps3table::tomame::{ToMameArgs, cmd_to_mame};
use cps3table::widescreen::{IdentifyArgs, cmd_identify};
use std::io::Write;

const HELP: &str = "\
cps3table: which halfwords of a CPS-3 program are instructions, from a dump of the game alone.

  cps3table                      (no arguments) opens the window
  cps3table identify <set or plain image> [--game NAME] [--rev TEXT] [--ultrabios]
  cps3table table <set> [--game NAME] [--rev TEXT] [--out DIR] [--images] [--ultrabios] [--widescreen]
                  [--makoto-fix]
  cps3table convert <image> --to custom|standard [--out DIR] [--name NAME]
  cps3table mame <Custom image> --table <name>-table.json --bios <key-0 BIOS> [--gfx SET] --out DIR
  cps3table from-darksoft <pack dir> --bank N --out DIR [--game NAME] [--gfx-variant S]
  cps3table to-darksoft <set or plain image> --pack <pack dir> --bank N [--widescreen] [--makoto-fix]
                        [--write]
  cps3table copy-bank <pack dir> --pack <other pack dir> --bank N|all [--to-bank M] [--write]
  cps3table pack-list <pack dir>
  cps3table slots --out <new pack dir> [--pack <pack dir>] --slot N=SOURCE ... [--widescreen N,N|all]
                  [--makoto-fix N,N|all] [--nos DIR] [--write]
  cps3table to-nos <pack dir> --out DIR
  cps3table to-mame <set> --out DIR [--format mame|mister|both] [--bios SET] [--makoto-fix]
  cps3table to-mame <pack dir> --bank N --out DIR [--format mame|mister|both] [--bios SET] [--makoto-fix]
  cps3table check <Standard image> <Custom image> [--list N]
  cps3table check --pack <Darksoft pack dir> --bank <0-7> [--list N]

identify  say what a set (or a plain program image) is, and write nothing: the game, the revision when the
          program is one of the official ones known by checksum, with --ultrabios Darksoft's changes that
          would be made, and whether one of this project's widescreen patches fits it. table and
          to-darksoft print the same lines before they start.
            --game NAME, --rev TEXT, --ultrabios    as for table
            --patches DIR  where the patch files are (default: the ones built into this program)
table     make the instruction table of an official NO CD set. <set> is a MAME set that holds the SIMM
          contents, as a .zip or a folder (chips <name>-simm1.0 .. simm1.3 and, where the game has them,
          <name>-simm2.0 .. simm2.3). Writes <name>-table.json and <name>-table.bin into --out (default: the
          current folder); with --images also <name>-standard.bin and <name>-custom.bin.
            --game NAME    sfiii2 sfiii sfiii3 jojo jojoba redearth warzard (default: from the chip names)
            --rev TEXT     which revision, when the set holds several (a part of the name is enough)
            --ultrabios    make, before the table is built, the changes Darksoft makes to a game for his
                           UltraSIMM kit: the region is read from the RAM byte his BIOS menu sets (in 3rd
                           Strike the no-CD flag too), the cart ID becomes CAP-33S-1, and for Red Earth 961121
                           the CD-drive check is taken out, and the call that commands the CD drive
                           (his Warzard fix of the 2021-04-02 pack)
            --widescreen   apply this project's widescreen patch first, when one fits the program, so the
                           table and the images are those of the widescreen game. A patch fits when the
                           program holds, at every place the patch changes, exactly the bytes the patch
                           was made against; nothing is written when none does. Patches exist for New
                           Generation 970204, Red Earth / Warzard 961121, JoJo's Venture 981202 and
                           990128, JoJo HFTF 990913, 990927 and 991015, 3rd Strike 990512 and 990608 (2nd
                           Impact needs none)
            --makoto-fix   put in Darksoft's fix of the Ken vs Makoto reset of 3rd Strike 990512 (the
                           game resets when Ken's neutral throw KOs Makoto; Capcom fixed it in 990608,
                           which also changed the balance, so tournaments play 990512): one halfword of
                           data, 0638FC62 000A -> 000B, and two dots in the date the game shows
                           (99.05.12). 990512 only; it stops for any other program. Darksoft's changes
                           (--ultrabios) put it in too: his bank 5 has it. His bank 6 (\"Makoto Fix\") is
                           Capcom's 990608
            --patches DIR  where the patch files are (default: the ones built into this program)
convert   convert a raw program image (the bytes from 06000000 on, 8 or 16 MB) between the two forms.
            --to custom    the image is a plain (Standard SH2) program; writes <name>-custom.bin and the table
            --to standard  the image is in key-0 (Custom SH2) form; writes <name>-standard.bin and the table
            --name NAME    name for the files written (default: the image's file name)
check     compare a Custom image with its Standard one (two raw files, or one bank of a Darksoft pack).
            --list N       how many stretches of each kind to list (default 20)
mame      make a MAME folder that runs a Custom SH2 image as a dead security cart does, with audit files.
from-darksoft
          take one bank (0 to 7) of a Darksoft UltraSIMM pack apart: bank<N>-standard.bin and
          bank<N>-custom.bin, and with --game a folder of MAME chips. <pack dir> is the folder that holds
          \"SIMM 1-2\" and \"SIMM 3-6\". Reads the pack only.
            --game NAME         make MAME chips for this game's machine and key
            --gfx-variant S     which graphics file when the pack has several for a SIMM (the text between
                                \"Final\" and \".bin\", for example _MakotoFIX)
to-darksoft
          put an official set or a plain program of your own into one bank of a pack: the Standard SH2
          program, the Custom SH2 program (its table is made on the way) and, from a set, the graphics
          chips. IT CHANGES THE PACK'S FILES IN PLACE: it only writes with --write, and you give it a COPY
          of your pack. Without --write it is a dry run that prints everything and writes nothing.
          Two things are done as Darksoft does them unless you say --no-ultrabios or --no-sums: his
          changes to the program (see --ultrabios above), and the sum bytes of the test menu's SIMM check.
            --pack DIR          the folder that holds \"SIMM 1-2\" and \"SIMM 3-6\": a COPY
            --game NAME, --rev TEXT    as for table
            --ultrabios, --no-ultrabios    make Darksoft's changes for his BIOS, or not (default: make them)
            --sums, --no-sums   bring every SIMM's byte sum to the value the SIMM check expects, with one
                                byte per SIMM (067FEE07 and 06FFEE07 in the program, 1FF703 of the last chip
                                of a graphics SIMM), or not (default: do)
            --simm1 table|darksoft    the sum byte of SIMM 1: table (default) brings its sum to the value
                                the SIMM check expects; darksoft puts in his own byte when the program is
                                one of his, for a file that is his byte for byte, and leaves it otherwise
            --widescreen, --makoto-fix, --patches DIR    as for table
            --gfx SET           a set to take the graphics chips from (default: the source set)
            --no-gfx            leave the bank's graphics as they are
            --gfx-variant S     as for from-darksoft
            --write             really write into the pack
copy-bank copy one bank of a pack into a bank of another pack as it is: the Standard SH2 program, the
          Custom SH2 program and the graphics, byte for byte. With your untouched original pack as the
          source it puts Darksoft's own version of a game back into a pack you have changed. The source
          is only read. IT CHANGES THE FILES OF --pack IN PLACE and only writes with --write.
            --pack DIR          the pack to write into: a COPY
            --bank N|all        the bank to take, 0 to 7, or all: every bank to its own number, which makes
                                the pack Darksoft's again
            --to-bank M         the bank to write (default: the same number; not with --bank all)
            --no-gfx            copy the two program files only
            --gfx-variant S     which graphics file of the source when it has several for a SIMM
            --to-gfx-variant S  which graphics file of --pack (default: as the source)
            --write             really write into --pack
pack-list say what each bank of a pack holds, as far as the tool can tell: Darksoft's own files by checksum,
          other programs by the widescreen patch that fits them or is in them. Reads the pack only.
            --patches DIR       where the patch files are (default: the ones built into this program)
slots     make a NEW pack folder with the game of your choice in each of the eight slots (banks). The pack
          given with --pack is only read: the new folder starts as a copy of it (or, without --pack, as
          eight empty banks), and each --slot then puts a game into a slot. Without --write only the plan
          is printed. --out (and --nos) must be new or empty folders: nothing is ever overwritten. The
          sources, the patches and the pack's files are all checked before the new folder is made; an error
          after that says the folder is unfinished.
            --out DIR           the pack folder to make
            --pack DIR          the pack to start from (only read)
            --slot N=SOURCE     what goes into slot N (0 to 7); may be given up to eight times. SOURCE is
                                bank:K (bank K of --pack: Standard SH2 program, Custom SH2 program and
                                graphics, byte for byte, as copy-bank does) or a set or plain image of
                                yours (written as to-darksoft writes it). A set of yours may also be a
                                game folder of one of Darksoft's \"standard SH2\" UniCD images, unpacked
                                (NG, WZ, JO, JB, S1, S2; the image's top folder is 2nd Impact): its
                                program is his Standard version of the game, its graphics come along
            --widescreen N,N|all    the slots to put the widescreen patch into; a slot named here and not
                                with --slot is the pack's own bank; a number named must have a patch that
                                fits, \"all\" takes the slots where one does. For a bank of the pack its
                                Standard program is taken as it is (Darksoft's changes as the pack has
                                them), patched and written again with a table of this tool
            --makoto-fix N,N|all    the slots to put the Makoto fix (see table) into, in the same way; a
                                number named must hold 3rd Strike 990512, \"all\" takes the slots that do
            --standard-fix, --no-standard-fix
                                correct Darksoft's Standard SH2 file of 2nd Impact in every slot of the new
                                pack that holds it (default: do). 2nd Impact's official program is in the
                                Custom (key 0) form; his Standard file is that program decoded, and it
                                still holds 348 instruction halfwords encrypted. The Standard program is
                                made anew from the bank's Custom program; the graphics stay as they are
            --game N=NAME       the game of slot N, for a plain image (or a set with chips this tool does
                                not name)
            --rev N=TEXT        for a set of slot N that holds several revisions: which one (a part of its
                                chip names)
            --no-gfx N,N|all    the slots given a set or image whose graphics stay as the new pack has them
            --ultrabios, --no-ultrabios, --sums, --no-sums, --simm1 table|darksoft
                                as for to-darksoft, for the sets and images written
            --gfx-variant S     work on this graphics file only, when the pack has several of a SIMM
                                (default: every game's graphics go into all of them)
            --nos DIR           also write the cps3-nos files of the new pack into DIR (see to-nos)
            --patches DIR       where the patch files are (default: the ones built into this program)
            --write             really make the pack
to-nos    write the files of a cps3-nos kit (github.com/herzmx/cps3-nos; NOS10 to NOS60) from a Darksoft
          pack: the same eight games in the same order, in that kit's byte order. Each program SIMM is
          written twice, as NOS10_Standard / NOS20_Standard and NOS10_Custom / NOS20_Custom; you write the
          pair that fits the CPU of the cartridge. This follows that project's description of its files
          and was checked against its own conversion script; it has not been run on such a kit. Reads the
          pack only (every file of it is checked for its size first), and overwrites nothing.
            --out DIR           the folder to write the NOS files into
to-mame   make the widescreen game for an emulator of the board with its real key: MAME's ordinary machines
          and the MiSTer core. It takes your official set, or one bank of a Darksoft pack, puts the
          widescreen patch in (it stops when none fits; a bank that has it already is taken as it is) and
          writes the program back encrypted with the game's key, as <out>/mame/<set>.zip under MAME's own
          chip names, with the graphics and the NO CD BIOS chip of your set. Darksoft's changes are NOT
          made here, and from a pack they are taken out again: the region is read where the official game
          reads it, and the cart ID carries the game code the official BIOS checks. Not for Red Earth and
          not for 4rd Strike.
            --out DIR           the folder to write into
            --game NAME, --rev TEXT    as for table (a set only)
            --bank N            the bank of the pack, 0 to 7 (a pack only)
            --gfx-variant S     which SIMM 5 file of the pack when it has several that differ in the bank
            --bios SET          a set of yours to take the NO CD BIOS chip from, when the source has none
                                (a pack has none; New Generation from a pack needs it for the game code)
            --format F          mame (default): <out>/mame; mister: <out>/mister, an MRA for Jotego's
                                jtcps3 core, its zip and a README.txt that says where they go on the SD
                                card (needs the BIOS chip); both
            --mister            the same as --format both
            --makoto-fix        put in the Makoto fix (see table); from a pack bank that has it, it is kept
            --patches DIR       where the patch files are (default: the ones built into this program)

table, convert and to-darksoft also take hints, each of which may be given more than once:
            --entry ADDR       an address that is code though nothing refers to it (hex)
            --code ADDR-ADDR   a range (inclusive, hex) to take as instructions whatever the analysis says
            --data ADDR-ADDR   a range (inclusive, hex) to take as data whatever the analysis says

The images hold game data: keep them to yourself. See README.md for what the commands do and how sure the
table is.";

const USAGE: &str = "usage: cps3table {identify,table,check,convert,mame,from-darksoft,to-darksoft,copy-bank,to-mame,pack-list,slots,to-nos} ...   \
                     (cps3table --help for the commands)";

/// What one command accepts: options that take a value, and switches.
struct Spec {
    options: &'static [&'static str],
    switches: &'static [&'static str],
}

#[derive(Default)]
struct Parsed {
    positional: Vec<String>,
    options: Vec<(&'static str, String)>,
    switches: Vec<&'static str>,
}

impl Parsed {
    fn last(&self, name: &str) -> Option<String> {
        self.options.iter().rev().find(|(n, _)| *n == name).map(|(_, v)| v.clone())
    }

    fn all(&self, name: &str) -> Vec<String> {
        self.options.iter().filter(|(n, _)| *n == name).map(|(_, v)| v.clone()).collect()
    }

    fn switch(&self, name: &str) -> bool {
        self.switches.contains(&name)
    }

    /// `--name` / `--no-name`: the last one given wins.
    fn toggle(&self, name: &str, default: bool) -> bool {
        let no = format!("no-{name}");
        self.switches
            .iter()
            .rev()
            .find_map(|s| {
                if *s == name {
                    Some(true)
                } else if *s == no {
                    Some(false)
                } else {
                    None
                }
            })
            .unwrap_or(default)
    }
}

/// The option a (possibly shortened) `--name` means.
fn lookup(spec: &Spec, name: &str) -> Result<(&'static str, bool), String> {
    let all = || spec.options.iter().map(|n| (*n, true)).chain(spec.switches.iter().map(|n| (*n, false)));
    if let Some(hit) = all().find(|(n, _)| *n == name) {
        return Ok(hit);
    }
    let fits: Vec<(&'static str, bool)> = all().filter(|(n, _)| n.starts_with(name)).collect();
    match fits.len() {
        1 => Ok(fits[0]),
        0 => Err(format!("unrecognized arguments: --{name}")),
        _ => Err(format!(
            "ambiguous option: --{name} could match {}",
            fits.iter().map(|(n, _)| format!("--{n}")).collect::<Vec<_>>().join(", ")
        )),
    }
}

fn parse(args: &[String], spec: &Spec) -> Result<Parsed, String> {
    let mut out = Parsed::default();
    let mut k = 0;
    let mut only_positional = false;
    while k < args.len() {
        let a = &args[k];
        k += 1;
        if only_positional || !a.starts_with("--") {
            out.positional.push(a.clone());
            continue;
        }
        if a == "--" {
            only_positional = true;
            continue;
        }
        let (name, inline) = match a[2..].split_once('=') {
            Some((n, v)) => (n, Some(v.to_string())),
            None => (&a[2..], None),
        };
        let (name, takes_value) = lookup(spec, name)?;
        if takes_value {
            let value = match inline {
                Some(v) => v,
                None => {
                    let v = args.get(k).cloned().ok_or_else(|| format!("argument --{name}: expected one argument"))?;
                    k += 1;
                    v
                }
            };
            out.options.push((name, value));
        } else {
            if inline.is_some() {
                return Err(format!("argument --{name}: ignored explicit argument"));
            }
            out.switches.push(name);
        }
    }
    Ok(out)
}

fn positionals(p: &Parsed, names: &[&str]) -> Result<(), String> {
    if p.positional.len() < names.len() {
        return Err(format!("the following arguments are required: {}", names[p.positional.len()..].join(", ")));
    }
    if p.positional.len() > names.len() {
        return Err(format!("unrecognized arguments: {}", p.positional[names.len()..].join(" ")));
    }
    Ok(())
}

fn required(p: &Parsed, name: &str) -> Result<String, String> {
    p.last(name).ok_or_else(|| format!("the following arguments are required: --{name}"))
}

fn number(p: &Parsed, name: &str) -> Result<Option<i64>, String> {
    match p.last(name) {
        None => Ok(None),
        Some(v) => {
            v.trim().parse::<i64>().map(Some).map_err(|_| format!("argument --{name}: invalid int value: '{v}'"))
        }
    }
}

enum Fail {
    /// The command line is wrong (exit code 2).
    Usage(String),
    /// The command could not do its work (exit code 1).
    Run(String),
}

/// --game, one of the games the tool knows.
fn game_choice(p: &Parsed) -> Result<Option<String>, String> {
    let game = p.last("game");
    if let Some(g) = &game
        && !GAMES.iter().any(|x| x.name == g)
    {
        let mut names: Vec<&str> = GAMES.iter().map(|x| x.name).collect();
        names.sort_unstable();
        return Err(format!("argument --game: invalid choice: '{g}' (choose from {})", names.join(", ")));
    }
    Ok(game)
}

fn required_number(p: &Parsed, name: &str) -> Result<i64, String> {
    number(p, name)?.ok_or_else(|| format!("the following arguments are required: --{name}"))
}

fn command(cmd: &str, rest: &[String], log: &mut dyn FnMut(&str)) -> Result<(), Fail> {
    let usage = Fail::Usage;
    match cmd {
        "identify" => {
            let spec = Spec { options: &["game", "rev", "patches"], switches: &["ultrabios"] };
            let p = parse(rest, &spec).map_err(usage)?;
            positionals(&p, &["source"]).map_err(usage)?;
            let a = IdentifyArgs {
                source: p.positional[0].clone(),
                game: game_choice(&p).map_err(usage)?,
                rev: p.last("rev"),
                ultrabios: if p.switch("ultrabios") { Some(true) } else { None },
                patches: p.last("patches"),
            };
            cmd_identify(&a, log).map(|_| ()).map_err(Fail::Run)
        }
        "copy-bank" => {
            let spec = Spec {
                options: &["pack", "bank", "to-bank", "gfx-variant", "to-gfx-variant"],
                switches: &["no-gfx", "write"],
            };
            let p = parse(rest, &spec).map_err(usage)?;
            positionals(&p, &["source"]).map_err(usage)?;
            let a = CopyBankArgs {
                source: p.positional[0].clone(),
                pack: required(&p, "pack").map_err(usage)?,
                bank: required(&p, "bank").map_err(usage)?,
                to_bank: number(&p, "to-bank").map_err(usage)?,
                no_gfx: p.switch("no-gfx"),
                gfx_variant: p.last("gfx-variant"),
                to_gfx_variant: p.last("to-gfx-variant"),
                write: p.switch("write"),
            };
            cmd_copy_bank(&a, log).map_err(Fail::Run)
        }
        "pack-list" => {
            let spec = Spec { options: &["patches"], switches: &[] };
            let p = parse(rest, &spec).map_err(usage)?;
            positionals(&p, &["pack"]).map_err(usage)?;
            let a = PackListArgs { pack: p.positional[0].clone(), patches: p.last("patches") };
            cmd_pack_list(&a, log).map(|_| ()).map_err(Fail::Run)
        }
        "slots" => {
            let spec = Spec {
                options: &[
                    "out",
                    "pack",
                    "slot",
                    "widescreen",
                    "makoto-fix",
                    "game",
                    "rev",
                    "no-gfx",
                    "simm1",
                    "gfx-variant",
                    "nos",
                    "patches",
                ],
                switches: &["ultrabios", "no-ultrabios", "sums", "no-sums", "standard-fix", "no-standard-fix", "write"],
            };
            let p = parse(rest, &spec).map_err(usage)?;
            positionals(&p, &[]).map_err(usage)?;
            let simm1 = p.last("simm1").unwrap_or_else(|| "table".to_string());
            if simm1 != "table" && simm1 != "darksoft" {
                return Err(Fail::Usage(format!(
                    "argument --simm1: invalid choice: '{simm1}' (choose from table, darksoft)"
                )));
            }
            let a = SlotsArgs {
                out: required(&p, "out").map_err(usage)?,
                pack: p.last("pack"),
                slot: p.all("slot"),
                widescreen: p.last("widescreen"),
                makoto_fix: p.last("makoto-fix"),
                game: p.all("game"),
                rev: p.all("rev"),
                standard_fix: p.toggle("standard-fix", true),
                no_gfx: p.last("no-gfx"),
                ultrabios: p.toggle("ultrabios", true),
                sums: p.toggle("sums", true),
                simm1_darksoft: simm1 == "darksoft",
                gfx_variant: p.last("gfx-variant"),
                nos: p.last("nos"),
                write: p.switch("write"),
                patches: p.last("patches"),
            };
            cmd_slots(&a, log).map_err(Fail::Run)
        }
        "to-nos" => {
            let spec = Spec { options: &["out"], switches: &[] };
            let p = parse(rest, &spec).map_err(usage)?;
            positionals(&p, &["pack"]).map_err(usage)?;
            let a = ToNosArgs { pack: p.positional[0].clone(), out: required(&p, "out").map_err(usage)? };
            cmd_to_nos(&a, log).map_err(Fail::Run)
        }
        "to-mame" => {
            let spec = Spec {
                options: &["out", "game", "rev", "bank", "gfx-variant", "bios", "format", "patches"],
                switches: &["mister", "makoto-fix"],
            };
            let p = parse(rest, &spec).map_err(usage)?;
            positionals(&p, &["source"]).map_err(usage)?;
            let format = p.last("format");
            if let Some(f) = &format
                && !["mame", "mister", "both"].contains(&f.as_str())
            {
                return Err(Fail::Usage(format!(
                    "argument --format: invalid choice: '{f}' (choose from mame, mister, both)"
                )));
            }
            let a = ToMameArgs {
                source: p.positional[0].clone(),
                out: required(&p, "out").map_err(usage)?,
                game: game_choice(&p).map_err(usage)?,
                rev: p.last("rev"),
                bank: number(&p, "bank").map_err(usage)?,
                gfx_variant: p.last("gfx-variant"),
                bios: p.last("bios"),
                format,
                mister: p.switch("mister"),
                makoto_fix: p.switch("makoto-fix"),
                patches: p.last("patches"),
            };
            cmd_to_mame(&a, log).map_err(Fail::Run)
        }
        "table" => {
            let spec = Spec {
                options: &["game", "rev", "out", "patches", "entry", "code", "data"],
                switches: &["images", "ultrabios", "widescreen", "makoto-fix"],
            };
            let p = parse(rest, &spec).map_err(usage)?;
            positionals(&p, &["set"]).map_err(usage)?;
            let game = game_choice(&p).map_err(usage)?;
            let a = TableArgs {
                set: p.positional[0].clone(),
                game,
                rev: p.last("rev"),
                out: p.last("out").unwrap_or_else(|| ".".to_string()),
                images: p.switch("images"),
                ultrabios: p.switch("ultrabios"),
                widescreen: p.switch("widescreen"),
                makoto_fix: p.switch("makoto-fix"),
                patches: p.last("patches"),
                entry: p.all("entry"),
                code: p.all("code"),
                data: p.all("data"),
            };
            cmd_table(&a, log).map_err(Fail::Run)
        }
        "convert" => {
            let spec = Spec { options: &["to", "out", "name", "entry", "code", "data"], switches: &[] };
            let p = parse(rest, &spec).map_err(usage)?;
            positionals(&p, &["image"]).map_err(usage)?;
            let to = required(&p, "to").map_err(usage)?;
            if to != "custom" && to != "standard" {
                return Err(Fail::Usage(format!(
                    "argument --to: invalid choice: '{to}' (choose from custom, standard)"
                )));
            }
            let a = ConvertArgs {
                image: p.positional[0].clone(),
                to_custom: to == "custom",
                out: p.last("out").unwrap_or_else(|| ".".to_string()),
                name: p.last("name"),
                entry: p.all("entry"),
                code: p.all("code"),
                data: p.all("data"),
            };
            cmd_convert(&a, log).map_err(Fail::Run)
        }
        "check" => {
            let spec = Spec { options: &["pack", "bank", "list"], switches: &[] };
            let p = parse(rest, &spec).map_err(usage)?;
            let a = CheckArgs {
                images: p.positional.clone(),
                pack: p.last("pack"),
                bank: number(&p, "bank").map_err(usage)?,
                list: number(&p, "list").map_err(usage)?.unwrap_or(20),
            };
            cmd_check(&a, log).map_err(Fail::Run)
        }
        "mame" => {
            let spec = Spec { options: &["table", "bios", "gfx", "out"], switches: &[] };
            let p = parse(rest, &spec).map_err(usage)?;
            positionals(&p, &["image"]).map_err(usage)?;
            let a = MameArgs {
                image: p.positional[0].clone(),
                table: required(&p, "table").map_err(usage)?,
                bios: required(&p, "bios").map_err(usage)?,
                gfx: p.last("gfx"),
                out: required(&p, "out").map_err(usage)?,
            };
            cmd_mame(&a, log).map_err(Fail::Run)
        }
        "from-darksoft" => {
            let spec = Spec { options: &["bank", "game", "gfx-variant", "out"], switches: &[] };
            let p = parse(rest, &spec).map_err(usage)?;
            positionals(&p, &["pack"]).map_err(usage)?;
            let a = FromDarksoftArgs {
                pack: p.positional[0].clone(),
                bank: required_number(&p, "bank").map_err(usage)?,
                game: game_choice(&p).map_err(usage)?,
                gfx_variant: p.last("gfx-variant"),
                out: required(&p, "out").map_err(usage)?,
            };
            cmd_from_darksoft(&a, log).map_err(Fail::Run)
        }
        "to-darksoft" => {
            let spec = Spec {
                options: &[
                    "pack",
                    "bank",
                    "game",
                    "rev",
                    "simm1",
                    "gfx",
                    "gfx-variant",
                    "patches",
                    "entry",
                    "code",
                    "data",
                ],
                switches: &[
                    "ultrabios",
                    "no-ultrabios",
                    "sums",
                    "no-sums",
                    "no-gfx",
                    "write",
                    "widescreen",
                    "makoto-fix",
                ],
            };
            let p = parse(rest, &spec).map_err(usage)?;
            positionals(&p, &["source"]).map_err(usage)?;
            let simm1 = p.last("simm1").unwrap_or_else(|| "table".to_string());
            if simm1 != "table" && simm1 != "darksoft" {
                return Err(Fail::Usage(format!(
                    "argument --simm1: invalid choice: '{simm1}' (choose from table, darksoft)"
                )));
            }
            let a = ToDarksoftArgs {
                source: p.positional[0].clone(),
                image: None,
                key0: false,
                pack: required(&p, "pack").map_err(usage)?,
                bank: required_number(&p, "bank").map_err(usage)?,
                game: game_choice(&p).map_err(usage)?,
                rev: p.last("rev"),
                ultrabios: Some(p.toggle("ultrabios", true)),
                sums: p.toggle("sums", true),
                simm1_darksoft: simm1 == "darksoft",
                widescreen: p.switch("widescreen"),
                makoto_fix: p.switch("makoto-fix"),
                patches: p.last("patches"),
                gfx: p.last("gfx"),
                no_gfx: p.switch("no-gfx"),
                gfx_variant: p.last("gfx-variant"),
                write: p.switch("write"),
                entry: p.all("entry"),
                code: p.all("code"),
                data: p.all("data"),
            };
            cmd_to_darksoft(&a, log).map_err(Fail::Run)
        }
        other => Err(Fail::Usage(format!(
            "argument cmd: invalid choice: '{other}' (choose from identify, table, check, convert, mame, from-darksoft, to-darksoft, copy-bank, to-mame, pack-list, slots, to-nos)"
        ))),
    }
}

/// Run the command line; returns the exit code.
pub fn run(args: &[String]) -> i32 {
    if args.iter().any(|a| a == "-h" || a == "--help") || args[0] == "help" {
        println!("{HELP}");
        return 0;
    }
    if args[0] == "--version" || args[0] == "-V" {
        println!("cps3table {}", env!("CARGO_PKG_VERSION"));
        return 0;
    }
    let stdout = std::io::stdout();
    let mut log = |line: &str| {
        let mut out = stdout.lock();
        let _ = writeln!(out, "{line}");
    };
    match command(&args[0], &args[1..], &mut log) {
        Ok(()) => 0,
        Err(Fail::Usage(msg)) => {
            eprintln!("{USAGE}");
            eprintln!("cps3table: error: {msg}");
            2
        }
        Err(Fail::Run(msg)) => {
            eprintln!("{msg}");
            1
        }
    }
}
