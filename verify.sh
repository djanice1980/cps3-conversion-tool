#!/usr/bin/env bash
# verify.sh: run the Rust cps3table and the Python tool it was ported from on the same inputs and compare
# what they write, case by case. One line per case: identical / DIFFERS.
#
#   ./verify.sh          make the Python references that are missing, run the Rust tool, compare
#   ./verify.sh refs     only make the Python references
#   ./verify.sh fresh    throw the Python references away first, then everything
#
# LOAD: everything runs ONE process after the other, each at the lowest CPU and disk priority (the LOW prefix
# below). A fresh run takes a good half hour for that reason; with the references kept, a few minutes.
#
# The cases:
#   table-*      table --images on six official sets (2nd Impact is read as the cart does); four of them again
#                with --ultrabios (Darksoft's changes for his BIOS); three with --widescreen, with and without
#                --ultrabios
#   custom-*     convert --to custom on every raw plain image ours-*.bin
#   hints-*      one convert --to custom with --entry, --code and --data
#   standard-*   convert --to standard on every Custom image the Python tool wrote for custom-*
# and, as extras (the commands that write no table, a set given as a folder, and the errors):
#   check-*, mame-*, folder-*, fromdarksoft-*, identify-*, tomame-* (from a set and from a bank of the pack),
#   packlist, slots-dryrun-*, error-*
# (a .zip that a case writes is compared member by member: names in order, contents, the fixed date)
# and the commands that write into a Darksoft pack:
#   todarksoft-*, copybank-*
# and the command that makes a new pack (and the files of a cps3-nos kit from it):
#   slots-write-*: each tool makes its own new pack under target/verify/ (slots-<tool>, slots-<tool>-nos); every
#                  file of it is hashed, then the folders are deleted again (they are 1.5 GB and more per tool)
#
# SAFETY: to-darksoft --write and copy-bank --write change a pack's files in place. This script never gives them
# the pack itself (CPS3_PACK), which is only read: each tool gets its own two copies under target/verify/
# (pack-<tool> and pack-<tool>-src), made here and deleted at the end when the steps pass. The pack's own files
# are hashed before and after.
#
# Everything is written under target/verify/ (py/<case>/ and rs/<case>/). Those folders hold program images
# of games: they stay out of the source tree, and target/ is in .gitignore.
#
# Where the inputs are (override with the environment variables):
#   CPS3TABLE_PY   the Python tool                         (tools/cps3table.py of the sf3-widescreen project)
#   CPS3_SETS      folder with the MAME sets               (sfiii2n.zip sfiii3nr1.zip sfiii3.zip jojo.zip
#                                                           jojoba.zip redearth.zip)
#   CPS3_IMAGES    folder with raw plain images ours-*.bin (and, for an extra, dsstd-3s.bin and dscus-3s.bin)
#   CPS3_PACK      a Darksoft pack folder, only read       (check-pack-*, fromdarksoft-*, todarksoft-*, copybank-*;
#                                                           left out when it is not there)
#   CPS3_BIOS      a key-0 BIOS file                       (extra mame-*; left out when it is not there)
#   CPS3_SET_HFTF1015  a set of JoJo HFTF 991015, whose chips have the same names as 990927's, so it cannot sit in
#                  CPS3_SETS as jojoba.zip too           (extras *-jojoba1015*; left out when it is not there)
#   CPS3_UNICD     the unpacked files of one of Darksoft's "standard SH2" UniCD images (the folder with NG, WZ,
#                  S1 ... in it), only read             (extras *-unicd-*; left out when it is not there)
#   CPS3_UNICD_CUSTOM  the same of a "custom SH2" image    (extra error-identify-unicd-custom)
set -u
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# local paths, kept out of the repository: a file verify.env next to this script that sets the variables
[ -f "$(dirname "$0")/verify.env" ] && . "$(dirname "$0")/verify.env"
PY="${CPS3TABLE_PY:-../CPS3-widescreen/tools/cps3table.py}"
SETS="${CPS3_SETS:-sets}"
IMGS="${CPS3_IMAGES:-images}"
PACK="${CPS3_PACK:-pack}"
BIOS="${CPS3_BIOS:-bios/custom-sh2-bios.u2}"
HFTF1015="${CPS3_SET_HFTF1015:-sets-991015/jojoba.zip}"
UNICD="${CPS3_UNICD:-unicd}"
UNICD_CUSTOM="${CPS3_UNICD_CUSTOM:-unicd-custom}"
V="$HERE/target/verify"
BIN="$HERE/target/release/cps3table"
MODE="${1:-all}"
LOW=(nice -n 19 chrt --idle 0 ionice -c 3)      # one process at a time, each run like this
PATCHES="$(dirname "$(dirname "$PY")")/patches"  # the Python tool's patch files
ST="$V/pack-stage"
NOFIT="$V/nofit"

[ -f "$PY" ] || { echo "the Python tool is not at $PY (set CPS3TABLE_PY)"; exit 2; }
if [ "$MODE" = fresh ]; then rm -rf "$V/py" "$ST" "$V/banks"; fi
mkdir -p "$V/py" "$V/rs" "$ST"

RUST=1
if [ "$MODE" = refs ]; then RUST=0; fi
if [ $RUST = 1 ] && [ ! -x "$BIN" ]; then echo "$BIN is not built: run  cargo build --release  first"; exit 2; fi
HAVE_PACK=0
if [ -d "$PACK/SIMM 1-2" ] && [ -d "$PACK/SIMM 3-6" ]; then HAVE_PACK=1; fi

# ---------------------------------------------------------------------------------------------------------------
# the acceptance cases: the files written must be the same bytes

py_case() {             # <case> <arguments of the tool...>: kept from run to run (a Python run takes 20 to 60 s)
    local name="$1"; shift
    local d="$V/py/$name"
    [ -f "$d/.done" ] && return 0
    rm -rf "$d"; mkdir -p "$d"
    if "${LOW[@]}" python3 "$PY" "$@" --out "$d" > "$d/report.txt" 2>&1; then touch "$d/.done"; fi
}

rs_case() {
    local name="$1"; shift
    local d="$V/rs/$name"
    rm -rf "$d"; mkdir -p "$d"
    "${LOW[@]}" "$BIN" "$@" --out "$d" > "$d/report.txt" 2>&1
    echo $? > "$d/.exit"
}

IMAGES=()
for f in "$IMGS"/ours-*.bin; do [ -f "$f" ] && IMAGES+=("$(basename "$f" .bin)"); done
WIDE=(sfiii3nr1 sfiii3 redearth)
WIDE2=(jojo jojoba)                             # the newer revisions of the two JoJo games, which have patches too
CASES1=(table-sfiii2n table-sfiii3nr1 table-sfiii3 table-jojo table-jojoba table-redearth table-redearth-ultrabios
        table-sfiii3nr1-ultrabios table-sfiii2n-ultrabios table-jojoba-ultrabios)
for n in "${WIDE[@]}"; do CASES1+=("table-$n-widescreen" "table-$n-widescreen-ultrabios"); done
for n in "${WIDE2[@]}"; do CASES1+=("table-$n-widescreen"); done
for n in "${IMAGES[@]}"; do CASES1+=("custom-$n"); done
CASES1+=(hints-ours-warzard)
CASES2=()
for n in "${IMAGES[@]}"; do CASES2+=("standard-$n"); done

phase1() {              # <py_case | rs_case>: the sets, and every plain image to Custom
    local run="$1" n
    $run table-sfiii2n table "$SETS/sfiii2n.zip" --images
    $run table-sfiii3nr1 table "$SETS/sfiii3nr1.zip" --images
    $run table-sfiii3 table "$SETS/sfiii3.zip" --images
    $run table-jojo table "$SETS/jojo.zip" --images
    $run table-jojoba table "$SETS/jojoba.zip" --images
    $run table-redearth table "$SETS/redearth.zip" --images
    $run table-redearth-ultrabios table "$SETS/redearth.zip" --images --ultrabios
    $run table-sfiii3nr1-ultrabios table "$SETS/sfiii3nr1.zip" --images --ultrabios
    $run table-sfiii2n-ultrabios table "$SETS/sfiii2n.zip" --images --ultrabios
    $run table-jojoba-ultrabios table "$SETS/jojoba.zip" --images --ultrabios
    for n in "${WIDE[@]}"; do
        $run "table-$n-widescreen" table "$SETS/$n.zip" --images --widescreen
        $run "table-$n-widescreen-ultrabios" table "$SETS/$n.zip" --images --widescreen --ultrabios
    done
    for n in "${WIDE2[@]}"; do
        $run "table-$n-widescreen" table "$SETS/$n.zip" --images --widescreen
    done
    for n in "${IMAGES[@]}"; do
        $run "custom-$n" convert "$IMGS/$n.bin" --to custom
    done
    $run hints-ours-warzard convert "$IMGS/ours-warzard.bin" --to custom \
        --entry 0600F1B2 --code 0611C8C0-0611C8C7 --data 06001660-06001660
}

phase2() {              # every Custom image the Python tool wrote in phase 1, back to Standard (same input for both)
    local run="$1" n
    for n in "${IMAGES[@]}"; do
        $run "standard-$n" convert "$V/py/custom-$n/$n-custom.bin" --to standard
    done
}

# ---------------------------------------------------------------------------------------------------------------
# the extras: the printed report, the exit code and whatever is written into the case's own out/ folder must be
# the same. @OUT@ in an argument stands for that folder.

x_case() {              # <py | rs> <case> <arguments of the tool...>
    local tool="$1" name="$2"; shift 2
    local d="$V/$tool/$name" args=() x
    if [ "$tool" = py ] && [ -f "$d/.done" ]; then return 0; fi
    rm -rf "$d"; mkdir -p "$d"
    for x in "$@"; do args+=("${x//@OUT@/$d/out}"); done
    if [ "$tool" = py ]; then
        "${LOW[@]}" python3 "$PY" "${args[@]}" > "$d/report.txt" 2>&1
        echo $? > "$d/.exit"; touch "$d/.done"
    else
        "${LOW[@]}" "$BIN" "${args[@]}" > "$d/report.txt" 2>&1
        echo $? > "$d/.exit"
    fi
}

EXTRAS=()
extras() {              # <py | rs> [list]: with "list", only fill EXTRAS with the names
    local t="$1" only="${2:-}" z
    x() {
        local name="$1"; shift
        if [ -n "$only" ]; then EXTRAS+=("$name"); else x_case "$t" "$name" "$@"; fi
    }
    x check-sfiii3 check "$V/py/table-sfiii3/sfiii3-standard.bin" "$V/py/table-sfiii3/sfiii3-custom.bin"
    if [ -f "$IMGS/dsstd-3s.bin" ] && [ -f "$IMGS/dscus-3s.bin" ]; then
        x check-darksoft-3s check "$IMGS/dsstd-3s.bin" "$IMGS/dscus-3s.bin" --list 5
    fi
    if [ -d "$PACK/SIMM 1-2" ]; then
        x check-pack-bank0 check --pack "$PACK" --bank 0
        x check-pack-bank3 check --pack "$PACK" --bank 3
    fi
    if [ $HAVE_PACK = 1 ]; then         # from-darksoft only reads the pack
        x fromdarksoft-bank5-sfiii3 from-darksoft "$PACK" --bank 5 --game sfiii3 --out @OUT@
        x fromdarksoft-bank2 from-darksoft "$PACK" --bank 2 --out @OUT@
        x error-fromdarksoft-bank9 from-darksoft "$PACK" --bank 9 --out @OUT@
    fi
    if [ -f "$BIOS" ]; then
        x mame-ours-3s mame "$V/py/custom-ours-3s/ours-3s-custom.bin" --table "$V/py/custom-ours-3s/ours-3s-table.json" \
            --bios "$BIOS" --gfx "$SETS/sfiii2n.zip" --out @OUT@
    fi
    if [ -d "$V/sets/sfiii3" ]; then
        x folder-sfiii3-rev table "$V/sets/sfiii3" --rev 990608 --game sfiii3 --out @OUT@
    fi
    # identify: every set, with and without Darksoft's changes; plain images; the patch files from a folder
    for z in sfiii3nr1 sfiii3 redearth jojo jojoba sfiii2n; do
        x "identify-$z" identify "$SETS/$z.zip"
        x "identify-$z-ultrabios" identify "$SETS/$z.zip" --ultrabios
    done
    if [ -f "$V/banks/bank5-standard.bin" ]; then
        x identify-bank5-image identify "$V/banks/bank5-standard.bin"
        x identify-bank5-image-game identify "$V/banks/bank5-standard.bin" --game sfiii3
        x identify-bank5-image-game-ultrabios identify "$V/banks/bank5-standard.bin" --game sfiii3 --ultrabios
    fi
    x identify-widescreen-image identify "$V/py/table-sfiii3nr1-widescreen/sfiii3-standard.bin" --game sfiii3
    x identify-patches-folder identify "$SETS/sfiii3.zip" --patches "$PATCHES"
    x identify-patches-two identify "$SETS/jojoba.zip" --patches "$V/patches-two"
    x identify-patches-missing identify "$SETS/sfiii3nr1.zip" --patches "$V/no-such-folder"
    x error-not-a-set table "$HERE/LICENSE" --out @OUT@
    x error-rev table "$SETS/sfiii3.zip" --rev nosuch --out @OUT@
    x error-size convert "$HERE/LICENSE" --to custom --out @OUT@
    x error-hint convert "$IMGS/ours-3s.bin" --to custom --entry 0600F1B3 --out @OUT@
    x error-range convert "$IMGS/ours-3s.bin" --to custom --code 06001000-06000FFE --out @OUT@
    # programs that no patch fits: a 3rd Strike image and a 3rd Strike set with two bytes changed inside one place
    # the patch changes (the nearest patch then fits at 38 of its 39 places)
    if [ -f "$NOFIT/.made" ]; then
        x identify-nofit-image identify "$NOFIT/sfiii3-standard-changed.bin" --game sfiii3
        x identify-nofit-set identify "$NOFIT/set"
        x error-table-widescreen-nofit table "$NOFIT/set" --widescreen --images --out @OUT@
        x error-tomame-nofit to-mame "$NOFIT/set" --mister --out @OUT@
    fi
    x error-widescreen-sfiii2n table "$SETS/sfiii2n.zip" --widescreen --images --out @OUT@
    # pack-list, and slots without --write: what a pack holds, the plan of a new pack, the errors (nothing is
    # written; the pack is only read)
    if [ $HAVE_PACK = 1 ]; then
        x packlist pack-list "$PACK"
        x slots-dryrun slots --out @OUT@ --pack "$PACK" --slot 1=bank:5 --slot 5=bank:1 --slot 3="$SETS/jojo.zip" \
            --slot 6=bank:6 --widescreen 1,3
        x slots-dryrun-all-nos slots --out @OUT@ --pack "$PACK" --slot 0=bank:2 --slot 2=bank:0 \
            --slot 7="$SETS/sfiii3nr1.zip" --widescreen all --no-gfx 7 --nos @OUT@-nos --no-ultrabios --no-sums \
            --simm1 darksoft
        x error-slots-twice slots --out @OUT@ --pack "$PACK" --slot 3=bank:1 --slot 3=bank:2
        x error-slots-no-slot slots --out @OUT@ --pack "$PACK"
        x error-slots-out-not-empty slots --out "$V/py" --pack "$PACK" --slot 1=bank:2 --write
        x error-slots-widescreen-list slots --out @OUT@ --pack "$PACK" --slot 1=bank:2 --widescreen 1,9
        x error-slots-game slots --out @OUT@ --pack "$PACK" --slot 1=bank:2 --game 2=sfiii3
        x error-tonos-there to-nos "$PACK" --out "$V/nos-there"
        # --widescreen alone names the pack's own bank; "all" takes every bank a patch fits
        x slots-dryrun-own-bank slots --out @OUT@ --pack "$PACK" --slot 1=bank:5 --widescreen 1,4
        x slots-dryrun-all-banks slots --out @OUT@ --pack "$PACK" --widescreen all
        x slots-dryrun-no-standard-fix slots --out @OUT@ --pack "$PACK" --slot 1=bank:5 --no-standard-fix
        x error-slots-widescreen-no-patch slots --out @OUT@ --pack "$PACK" --widescreen 2
        x error-slots-game-bank slots --out @OUT@ --pack "$PACK" --slot 1=bank:2 --game 1=sfiii3
        x error-slots-nogfx-bank slots --out @OUT@ --pack "$PACK" --slot 1=bank:2 --no-gfx 1
        x error-slots-nos-not-empty slots --out @OUT@ --pack "$PACK" --slot 1=bank:2 --nos "$V/py"
        x error-slots-rev-bank slots --out @OUT@ --pack "$PACK" --slot 1=bank:2 --rev 1=x
    fi
    x error-slots-widescreen-no-slot slots --out @OUT@ --slot 4="$SETS/sfiii3nr1.zip" --widescreen 3
    x error-slots-set-no-patch slots --out @OUT@ --slot 3="$SETS/sfiii2n.zip" --widescreen 3
    x error-tonos-short-file to-nos "$V/short-pack" --out @OUT@
    # a merged set with two revisions of the program: which one goes in is said with --rev N=TEXT
    if [ -f "$MERGED" ]; then
        x slots-dryrun-merged-rev slots --out @OUT@ --slot 3="$MERGED" --rev 3=990608 --widescreen 3
        x error-slots-merged-no-rev slots --out @OUT@ --slot 3="$MERGED" --widescreen 3
    fi
    x slots-dryrun-no-pack slots --out @OUT@ --slot 4="$SETS/sfiii3nr1.zip" --widescreen 4
    x error-slots-bank-without-pack slots --out @OUT@ --slot 3=bank:1
    x error-slots-source-missing slots --out @OUT@ --slot 3="$V/no-such-set.zip"
    x error-slots-out-is-pack slots --pack "$V/fake-pack" --out "$V/fake-pack" --slot 1=bank:2 --write
    x error-slots-not-a-pack slots --pack "$V/py" --out @OUT@ --slot 1=bank:2
    x error-tonos-not-a-pack to-nos "$V/py" --out @OUT@
    x error-identify-size identify "$HERE/LICENSE"
    # a plain 2nd Impact image named as such: no patch needed (the stock Standard image of bank 2)
    if [ -f "$V/banks/bank2-standard.bin" ]; then
        x identify-bank2-image-game-sfiii2 identify "$V/banks/bank2-standard.bin" --game sfiii2
        x identify-bank2-image identify "$V/banks/bank2-standard.bin"
    fi
    # to-mame: the widescreen game as a MAME set and as MiSTer files
    x tomame-sfiii3nr1-mister to-mame "$SETS/sfiii3nr1.zip" --mister --out @OUT@
    x tomame-sfiii3-mister-bios to-mame "$SETS/sfiii3.zip" --mister --bios "$SETS/sfiii3nr1.zip" --out @OUT@
    x tomame-sfiii3-no-bios to-mame "$SETS/sfiii3.zip" --out @OUT@
    x tomame-jojoba-mister to-mame "$SETS/jojoba.zip" --mister --out @OUT@
    x tomame-jojo to-mame "$SETS/jojo.zip" --out @OUT@
    x tomame-jojoba to-mame "$SETS/jojoba.zip" --out @OUT@
    x tomame-jojo-mister to-mame "$SETS/jojo.zip" --mister --out @OUT@
    # JoJo HFTF 991015, the last revision
    if [ -f "$HFTF1015" ]; then
        x identify-jojoba1015 identify "$HFTF1015"
        x identify-jojoba1015-ultrabios identify "$HFTF1015" --ultrabios
        x table-jojoba1015-widescreen-ultrabios table "$HFTF1015" --images --widescreen --ultrabios --out @OUT@
        x tomame-jojoba1015-mister to-mame "$HFTF1015" --mister --out @OUT@
    fi
    if [ -d "$V/bios-folder" ]; then
        x tomame-sfiii3-bios-folder to-mame "$SETS/sfiii3.zip" --mister --bios "$V/bios-folder" --out @OUT@
    fi
    x error-tomame-sfiii3-mister-no-bios to-mame "$SETS/sfiii3.zip" --mister --out @OUT@
    x error-tomame-redearth to-mame "$SETS/redearth.zip" --mister --out @OUT@
    x error-tomame-sfiii2n to-mame "$SETS/sfiii2n.zip" --mister --out @OUT@
    if [ -d "$V/sets/sfiii3" ]; then
        x error-tomame-folder-no-gfx to-mame "$V/sets/sfiii3" --out @OUT@
    fi
    # to-mame --format, and from a bank of a pack (Darksoft's changes taken out; the BIOS from a set)
    x tomame-sfiii3nr1-format-mister to-mame "$SETS/sfiii3nr1.zip" --format mister --out @OUT@
    x tomame-jojoba-format-both to-mame "$SETS/jojoba.zip" --format both --out @OUT@
    x error-tomame-mister-and-format to-mame "$SETS/sfiii3nr1.zip" --mister --format mame --out @OUT@
    x error-tomame-bank-on-set to-mame "$SETS/sfiii3nr1.zip" --bank 3 --out @OUT@
    # the Makoto fix (Darksoft's fix of the Ken vs Makoto reset; 3rd Strike 990512 only)
    x tomame-sfiii3nr1-makoto to-mame "$SETS/sfiii3nr1.zip" --makoto-fix --format both --out @OUT@
    x error-tomame-sfiii3-makoto to-mame "$SETS/sfiii3.zip" --makoto-fix --bios "$SETS/sfiii3nr1.zip" --out @OUT@
    x table-sfiii3nr1-makoto-widescreen table "$SETS/sfiii3nr1.zip" --makoto-fix --widescreen --images --out @OUT@
    x slots-dryrun-makoto-set slots --out @OUT@ --slot 6="$SETS/sfiii3nr1.zip" --widescreen 6 --makoto-fix 6 \
        --no-ultrabios
    x slots-dryrun-makoto-ultrabios slots --out @OUT@ --slot 6="$SETS/sfiii3nr1.zip" --widescreen 6 --makoto-fix 6
    x error-slots-makoto-no-slot slots --out @OUT@ --slot 4="$SETS/sfiii3nr1.zip" --makoto-fix 3
    x error-slots-makoto-990608 slots --out @OUT@ --slot 4="$SETS/sfiii3.zip" --makoto-fix 4
    # a game folder of a UniCD image as a source
    if [ -d "$UNICD/S1" ]; then
        x identify-unicd-s1 identify "$UNICD/S1" --ultrabios
        x identify-unicd-wz identify "$UNICD/WZ" --ultrabios
        x identify-unicd-2i identify "$UNICD"
        x slots-dryrun-unicd slots --out @OUT@ --slot 6="$UNICD/S1" --slot 1="$UNICD/WZ" --slot 2="$UNICD" --widescreen 6
    fi
    if [ -d "$UNICD_CUSTOM/S1" ]; then
        x error-identify-unicd-custom identify "$UNICD_CUSTOM/S1"
    fi
    x error-check-size check "$HERE/LICENSE" "$HERE/LICENSE"
    if [ $HAVE_PACK = 1 ]; then
        x tomame-pack-bank5-both to-mame "$PACK" --bank 5 --format both --bios "$SETS/sfiii3nr1.zip" --out @OUT@
        x tomame-pack-bank6 to-mame "$PACK" --bank 6 --bios "$SETS/sfiii3nr1.zip" --out @OUT@
        x tomame-pack-bank3 to-mame "$PACK" --bank 3 --out @OUT@
        x tomame-pack-bank4 to-mame "$PACK" --bank 4 --out @OUT@
        x error-tomame-pack-bank0-no-bios to-mame "$PACK" --bank 0 --out @OUT@
        x error-tomame-pack-bank1 to-mame "$PACK" --bank 1 --out @OUT@
        x error-tomame-pack-bank2 to-mame "$PACK" --bank 2 --out @OUT@
        x error-tomame-pack-no-bank to-mame "$PACK" --out @OUT@
        x error-tomame-pack-game to-mame "$PACK" --bank 5 --game sfiii3 --out @OUT@
        x error-tomame-pack-mister-no-bios to-mame "$PACK" --bank 5 --format mister --out @OUT@
        x error-tomame-pack-bank6-makoto to-mame "$PACK" --bank 6 --makoto-fix --bios "$SETS/sfiii3nr1.zip" --out @OUT@
        x slots-dryrun-makoto-all slots --out @OUT@ --pack "$PACK" --slot 3="$SETS/sfiii3nr1.zip" --makoto-fix all \
            --no-ultrabios
        x error-slots-makoto-bank6 slots --out @OUT@ --pack "$PACK" --makoto-fix 6
        x error-check-pack-file check "$PACK/SIMM 1-2/Standard SH2/SIMM1_Jumper_U9_StandardSH2.bin" \
            "$PACK/SIMM 1-2/Custom SH2/SIMM1_Jumper_U9_CustomSH2.bin"
    fi
}

# ---------------------------------------------------------------------------------------------------------------
# to-darksoft and copy-bank: each tool works on its own two copies of the pack, one step after the other; after
# every step the files of both copies are hashed (target/verify/pack-stage/<tool>-<step>.sums). The Python
# tool's reports and hashes are kept from run to run, like its other references.

sums() {                # <folder>: the SHA-256 of every file in it, by its name inside the folder
    (cd "$1" && find . -type f -print0 | sort -z | "${LOW[@]}" xargs -0 sha256sum)
}

changed_banks() {       # <copy>: "<file> bank <n>" for every eighth of a file that differs from the pack's
    local copy="$1" f rel size len b
    while IFS= read -r -d '' f; do
        rel="${f#"$PACK/"}"
        size=$(stat -c %s "$f")
        if [ $((size % 8)) != 0 ] || [ "$(stat -c %s "$copy/$rel" 2>/dev/null)" != "$size" ]; then
            echo "$rel size"; continue
        fi
        len=$((size / 8))
        for b in 0 1 2 3 4 5 6 7; do
            cmp -s -i $((b * len)) -n $len "$f" "$copy/$rel" || echo "$rel bank $b"
        done
    done < <(find "$PACK" -type f -print0 | sort -z)
}

PACKSTEPS=()
pack_steps() {          # <step function>: the steps, in order. $copy and $src are the tool's two copies.
    local step="$1" b g
    $step todarksoft-dryrun-jojo-bank7 to-darksoft "$SETS/jojo.zip" --pack "$copy" --bank 7
    $step todarksoft-write-jojo-bank7 to-darksoft "$SETS/jojo.zip" --pack "$copy" --bank 7 --write
    $step todarksoft-write-redearth-ultrabios-bank2 to-darksoft "$SETS/redearth.zip" --ultrabios --pack "$copy" --bank 2 --write
    if [ -d "$UNICD/S1" ]; then
        $step todarksoft-write-unicd-s1-bank6 to-darksoft "$UNICD/S1" --widescreen --pack "$copy" --bank 6 --write
    fi
    $step todarksoft-write-ours-ng-bank0 to-darksoft "$IMGS/ours-ng.bin" --pack "$copy" --bank 0 --no-gfx --write \
        --entry 0600F1B2
    # a key-0 set, with the graphics chips of another set (which has SIMM 6 too)
    $step todarksoft-write-sfiii2n-gfx-sfiii3-bank4 to-darksoft "$SETS/sfiii2n.zip" --gfx "$SETS/sfiii3.zip" --pack "$copy" \
        --bank 4 --write
    # without Darksoft's changes and without the sum bytes
    $step todarksoft-write-jojo-noultrabios-nosums-bank7 to-darksoft "$SETS/jojo.zip" --pack "$copy" --bank 7 \
        --no-ultrabios --no-sums --write
    # the defaults on a key-0 source (padding kept XORed, graphics sum bytes)
    $step todarksoft-write-sfiii2n-bank2 to-darksoft "$SETS/sfiii2n.zip" --pack "$copy" --bank 2 --write
    # the defaults on a game with one program SIMM (SIMM 2 filled and its sum byte set)
    $step todarksoft-write-redearth-bank1 to-darksoft "$SETS/redearth.zip" --pack "$copy" --bank 1 --write
    # dry runs: a set into the bank that holds Darksoft's version of it; a plain image with --game, and the
    # switches given twice (the last one wins: changes made, sums not)
    $step todarksoft-dryrun-sfiii3nr1-bank5 to-darksoft "$SETS/sfiii3nr1.zip" --pack "$copy" --bank 5
    $step todarksoft-dryrun-ours-3s-game-bank6 to-darksoft "$IMGS/ours-3s.bin" --game sfiii3 --pack "$copy" --bank 6 \
        --no-gfx --no-ultrabios --ultrabios --sums --no-sums
    $step error-todarksoft-bank9 to-darksoft "$SETS/jojo.zip" --pack "$copy" --bank 9 --write
    # the widescreen patch: three sets, and the Standard images of four stock banks
    $step todarksoft-widescreen-sfiii3nr1-bank5 to-darksoft "$SETS/sfiii3nr1.zip" --pack "$copy" --bank 5 --widescreen --write
    $step todarksoft-widescreen-sfiii3-bank6 to-darksoft "$SETS/sfiii3.zip" --pack "$copy" --bank 6 --no-gfx --widescreen --write
    $step todarksoft-widescreen-redearth-bank1 to-darksoft "$SETS/redearth.zip" --pack "$copy" --bank 1 --widescreen --write
    # the newer revisions of the two JoJo games, from the sets
    $step todarksoft-widescreen-jojo-bank3 to-darksoft "$SETS/jojo.zip" --pack "$copy" --bank 3 --widescreen --write
    $step todarksoft-widescreen-jojoba-bank4 to-darksoft "$SETS/jojoba.zip" --pack "$copy" --bank 4 --widescreen --write
    for b in 0:sfiii 3:jojo 4:jojoba 7:sfiii3; do
        g="${b#*:}"; b="${b%%:*}"
        $step "todarksoft-widescreen-bank$b-image-$g" to-darksoft "$V/banks/bank$b-standard.bin" --game "$g" \
            --pack "$copy" --bank "$b" --widescreen --write
    done
    # Darksoft's own byte in SIMM 1
    $step todarksoft-simm1-darksoft-sfiii3nr1-bank5 to-darksoft "$SETS/sfiii3nr1.zip" --pack "$copy" --bank 5 \
        --simm1 darksoft --write
    $step todarksoft-simm1-darksoft-sfiii2n-bank2 to-darksoft "$SETS/sfiii2n.zip" --pack "$copy" --bank 2 \
        --simm1 darksoft --write
    # the Makoto fix without Darksoft's changes (they put it in themselves), and where it does not fit
    $step todarksoft-makoto-noultrabios-sfiii3nr1-bank5 to-darksoft "$SETS/sfiii3nr1.zip" --pack "$copy" --bank 5 \
        --no-ultrabios --makoto-fix --widescreen --no-gfx --write
    $step error-todarksoft-makoto-sfiii3 to-darksoft "$SETS/sfiii3.zip" --pack "$copy" --bank 6 --makoto-fix --write
    # copy-bank between the two copies: the stock bank back into the changed copy, a changed bank into the other
    $step copybank-dryrun-bank6 copy-bank "$src" --pack "$copy" --bank 6
    $step copybank-write-bank6 copy-bank "$src" --pack "$copy" --bank 6 --write
    $step copybank-write-bank5-to-bank3-no-gfx copy-bank "$copy" --pack "$src" --bank 5 --to-bank 3 --no-gfx --write
    $step copybank-write-bank1-to-bank0-same-pack copy-bank "$copy" --pack "$copy" --bank 1 --to-bank 0 --write
    $step error-copybank-same-bank copy-bank "$copy" --pack "$copy" --bank 1 --write
    $step error-copybank-bank9 copy-bank "$src" --pack "$copy" --bank 9 --write
    # all eight banks at once
    $step copybank-dryrun-all copy-bank "$src" --pack "$copy" --bank all
    $step copybank-write-all copy-bank "$src" --pack "$copy" --bank all --write
    $step error-copybank-all-to-bank copy-bank "$src" --pack "$copy" --bank all --to-bank 3 --write
    $step error-copybank-all-same-pack copy-bank "$copy" --pack "$copy" --bank all --write
}

# ---------------------------------------------------------------------------------------------------------------
# slots --write: each tool makes a new pack (and its cps3-nos files) in a folder of its own. The pack is only
# read. Every file made is hashed; the folders are deleted again right away. The Python tool's report and hashes
# are kept from run to run.

SLOTCASES=()
TWO=0                   # 1 once the pack with two files of SIMM 5 is made
slots_made() {          # <py | rs> <case> <arguments of slots after --out and --nos>
    local tool="$1" name="$2"; shift 2
    local d="$V/$tool/$name" out
    case "$tool" in py) out="$V/slots-py" ;; rs) out="$V/slots-rs" ;; *) return 1 ;; esac
    if [ "$tool" = py ] && [ -f "$d/.done" ]; then return 0; fi
    rm -rf "$d"; mkdir -p "$d"
    if [ "$tool" = py ]; then
        rm -rf "$V/slots-py" "$V/slots-py-nos"
        "${LOW[@]}" python3 "$PY" slots --out "$out" --nos "$out-nos" "$@" > "$d/report.txt" 2>&1
    else
        rm -rf "$V/slots-rs" "$V/slots-rs-nos"
        "${LOW[@]}" "$BIN" slots --out "$out" --nos "$out-nos" "$@" > "$d/report.txt" 2>&1
    fi
    echo $? > "$d/.exit"
    { [ -d "$out" ] && sums "$out" | sed 's#  \./#  pack/#'; [ -d "$out-nos" ] && sums "$out-nos" | sed 's#  \./#  nos/#'; } \
        > "$d/files.sums"
    if [ "$tool" = py ]; then
        rm -rf "$V/slots-py" "$V/slots-py-nos"; touch "$d/.done"
    else
        rm -rf "$V/slots-rs" "$V/slots-rs-nos"
    fi
}

slot_runs() {           # <py | rs> [list]: with "list", only fill SLOTCASES with the names
    local t="$1" only="${2:-}"
    s() {
        local name="$1"; shift
        if [ -n "$only" ]; then SLOTCASES+=("$name"); else slots_made "$t" "$name" "$@"; fi
    }
    # banks moved, the widescreen patch put into a moved bank, a set written with the patch, a bank left alone,
    # and the pack's own bank 4 patched in its slot (--widescreen 4 with no --slot 4)
    s slots-write --pack "$PACK" --slot 1=bank:5 --slot 5=bank:1 --slot 3="$SETS/jojo.zip" --slot 6=bank:6 \
        --widescreen 1,3,4 --write
    # a pack with two files of one graphics SIMM (as the 2021-04-02 pack has): every game's graphics go into both
    if [ "$TWO" = 1 ]; then
        s slots-write-two-graphics-files --pack "$V/pack-two" --slot 1=bank:5 \
            --slot 3="$SETS/sfiii3nr1.zip" --write
    fi
}

fresh_copy() {          # <folder under target/verify>: a copy of the pack with no link into it
    local to="$1"
    case "$to" in "$V/pack-py" | "$V/pack-rs" | "$V/pack-py-src" | "$V/pack-rs-src") ;; *) echo "refusing $to" >&2; return 1 ;; esac
    rm -rf "$to"
    "${LOW[@]}" cp -rL --reflink=auto "$PACK" "$to" || { echo "the pack could not be copied to $to" >&2; return 1; }
    if [ -n "$(find "$to" -type l -print -quit)" ] || [ "$(realpath "$to")" = "$(realpath "$PACK")" ]; then
        echo "$to is not a separate copy" >&2; rm -rf "$to"; return 1
    fi
    sums "$to" | cmp -s - "$ST/pack-before.sums" || { echo "$to is not the pack, byte for byte" >&2; return 1; }
}

pack_seq() {            # <py | rs>
    local tool="$1" copy="$V/pack-$1" src="$V/pack-$1-src" k=0
    one() {             # <case> <arguments of the tool...>: never kept; then both copies are hashed
        local name="$1"; shift
        rm -rf "$V/$tool/$name"
        x_case "$tool" "$name" "$@"
        k=$((k + 1))
        { sums "$copy" | sed 's#  \./#  copy/#'; sums "$src" | sed 's#  \./#  src/#'; } > "$ST/$tool-$k.sums"
        if [ $k = 2 ]; then changed_banks "$copy" > "$ST/$tool-2.banks"; fi
    }
    rm -f "$ST/$tool".done "$ST/$tool"-*.sums "$ST/$tool"-*.banks
    fresh_copy "$copy" && fresh_copy "$src" || return 1
    { sums "$copy" | sed 's#  \./#  copy/#'; sums "$src" | sed 's#  \./#  src/#'; } > "$ST/$tool-0.sums"
    pack_steps one
    declare -f pack_steps | sha256sum > "$ST/$tool.done"
    if [ "$tool" = py ]; then rm -rf "$copy" "$src"; fi        # the Python side is its reports and hashes now
}

name_step() { PACKSTEPS+=("$1"); }

# ---------------------------------------------------------------------------------------------------------------
# the inputs that are made here (all under target/verify)

# a merged set as a folder: the program chips of sfiii3.zip unpacked
if [ ! -d "$V/sets/sfiii3" ] && command -v unzip > /dev/null; then
    mkdir -p "$V/sets/sfiii3"
    unzip -j -o -q "$SETS/sfiii3.zip" '*-simm1.*' '*-simm2.*' -d "$V/sets/sfiii3" || rm -rf "$V/sets/sfiii3"
fi
# a folder that holds two of the patch files only
if [ ! -d "$V/patches-two" ] && [ -d "$PATCHES" ]; then
    mkdir -p "$V/patches-two"
    cp "$PATCHES/bank5-sfiii-3rd-strike.json" "$PATCHES/bank6-sfiii-makoto-fix.json" "$V/patches-two/"
fi
# a folder that holds a NO CD BIOS chip (the one of sfiii3nr1.zip)
if [ ! -d "$V/bios-folder" ] && command -v unzip > /dev/null; then
    mkdir -p "$V/bios-folder"
    unzip -j -o -q "$SETS/sfiii3nr1.zip" '*.u2' -d "$V/bios-folder" || rm -rf "$V/bios-folder"
fi
# for the errors of slots and to-nos: a folder that looks like a pack by its one subfolder, a folder that holds a
# NOS file already, and a pack whose first file is 5 bytes long (all of them empty of any game data)
mkdir -p "$V/fake-pack/SIMM 1-2" "$V/nos-there" "$V/short-pack/SIMM 1-2/Standard SH2"
[ -e "$V/nos-there/NOS10_Standard" ] || : > "$V/nos-there/NOS10_Standard"
printf 'short' > "$V/short-pack/SIMM 1-2/Standard SH2/SIMM1_Jumper_U9_StandardSH2.bin"
# a merged set with two revisions of 3rd Strike's program, for slots --rev: sfiii3.zip with each of its 990608
# program chips written a second time under the name 990512 (the same bytes: only the choice of a revision is
# tested). It holds game data, so it lives under target/verify only and is deleted again at the end.
MERGED="$V/merged/sfiii3.zip"
rm -f "$V/merged/sfiii3.zip"
if [ -f "$SETS/sfiii3.zip" ]; then
    mkdir -p "$V/merged"
    "${LOW[@]}" python3 -c '
import sys, zipfile
src, out = sys.argv[1:3]
with zipfile.ZipFile(src) as zi, zipfile.ZipFile(out, "w", zipfile.ZIP_STORED) as zo:
    for info in zi.infolist():
        data = zi.read(info)
        zo.writestr(info.filename, data)
        if "(__990608)-simm1" in info.filename or "(__990608)-simm2" in info.filename:
            zo.writestr(info.filename.replace("990608", "990512"), data)
' "$SETS/sfiii3.zip" "$MERGED" || rm -f "$V/merged/sfiii3.zip"
fi
# the Standard images of the stock pack's banks (made with the Python tool, which only reads the pack)
if [ $HAVE_PACK = 1 ]; then
    for b in 0 2 3 4 5 7; do
        [ -f "$V/banks/bank$b-standard.bin" ] && continue
        mkdir -p "$V/banks"
        "${LOW[@]}" python3 "$PY" from-darksoft "$PACK" --bank $b --out "$V/banks" > /dev/null 2>&1
        rm -f "$V/banks/bank$b-custom.bin"
    done
    sums "$PACK" > "$ST/pack-before.sums"
fi

# ---------------------------------------------------------------------------------------------------------------
# the runs, one after the other

phase1 py_case
[ $RUST = 1 ] && phase1 rs_case
phase2 py_case
[ $RUST = 1 ] && phase2 rs_case
# programs that no patch fits, made from the plain 3rd Strike image of a case above and from the chips of the set:
# two bytes turned over inside the first place the patch changes (060053DC on)
FLIP='
import sys
d = bytearray(open(sys.argv[1], "rb").read())
for a in sys.argv[2:]:
    d[int(a, 16)] ^= 0xFF
open(sys.argv[1], "wb").write(d)
'
if [ ! -f "$NOFIT/.made" ] && [ -f "$V/py/table-sfiii3nr1/sfiii3-standard.bin" ] && command -v unzip > /dev/null; then
    rm -rf "$NOFIT"; mkdir -p "$NOFIT/set"
    cp "$V/py/table-sfiii3nr1/sfiii3-standard.bin" "$NOFIT/sfiii3-standard-changed.bin" \
        && unzip -j -o -q "$SETS/sfiii3nr1.zip" -d "$NOFIT/set" \
        && python3 -I -c "$FLIP" "$NOFIT/sfiii3-standard-changed.bin" 53DC 53DD \
        && python3 -I -c "$FLIP" "$NOFIT/set/sfiii3-simm1.0" 14F7 14F8 \
        && touch "$NOFIT/.made"
fi
extras py
[ $RUST = 1 ] && extras rs
if [ $HAVE_PACK = 1 ]; then
    if ! declare -f pack_steps | sha256sum | cmp -s - "$ST/py.done"; then pack_seq py; fi
    [ $RUST = 1 ] && pack_seq rs
    # a copy of the pack with SIMM 5 in two files, as a source for slots (only read; deleted again below)
    rm -rf "$V/pack-two"
    "${LOW[@]}" cp -rL --reflink=auto "$PACK" "$V/pack-two" \
        && mv "$V/pack-two/SIMM 3-6/SIMM5_Final.bin" "$V/pack-two/SIMM 3-6/SIMM5_Final_MakotoFIX.bin" \
        && "${LOW[@]}" cp --reflink=auto "$V/pack-two/SIMM 3-6/SIMM5_Final_MakotoFIX.bin" "$V/pack-two/SIMM 3-6/SIMM5_Final_reTHIRD.bin" \
        && TWO=1 || rm -rf "$V/pack-two"
    slot_runs py
    [ $RUST = 1 ] && slot_runs rs
    rm -rf "$V/pack-two"
fi
[ $RUST = 1 ] || { echo "Python references are in $V/py"; exit 0; }

# ---------------------------------------------------------------------------------------------------------------
# the comparison

FIELDS='
import json, sys
a, b = (json.load(open(p)) for p in sys.argv[1:3])
keys = ("instructions", "padding", "code_regions", "instruction_runs", "padding_runs", "data_runs", "plain_sha256")
bad = [k for k in keys if a.get(k) != b.get(k)]
print(",".join(bad))
sys.exit(1 if bad else 0)
'

same_report() {         # <case>: the printed reports, with the two output folders (and pack copies) made the same
    diff -q <(sed "s#$V/py/$1#OUT#g; s#$V/pack-py-src#PACKSRC#g; s#$V/pack-py#PACKCOPY#g" "$V/py/$1/report.txt" 2>/dev/null) \
            <(sed "s#$V/rs/$1#OUT#g; s#$V/pack-rs-src#PACKSRC#g; s#$V/pack-rs#PACKCOPY#g" "$V/rs/$1/report.txt" 2>/dev/null) > /dev/null \
        && [ -f "$V/py/$1/report.txt" ] && [ -f "$V/rs/$1/report.txt" ]
}

ZIPS='
import sys, zipfile
a, b = (zipfile.ZipFile(p) for p in sys.argv[1:3])
names = a.namelist()
ok = (names == b.namelist() and names == sorted(names)
      and all(i.date_time == (1996, 12, 24, 23, 32, 0) for z in (a, b) for i in z.infolist())
      and all(a.read(n) == b.read(n) for n in names))
sys.exit(0 if ok else 1)
'

fail=0
compare() {
    local name="$1" p="$V/py/$1" r="$V/rs/$1" f b n=0 bad="" note=""
    if [ ! -f "$p/.done" ]; then echo "$name: NO PYTHON REFERENCE (see $p/report.txt)"; fail=1; return; fi
    if [ "$(cat "$r/.exit" 2>/dev/null)" != 0 ]; then echo "$name: THE RUST TOOL FAILED (see $r/report.txt)"; fail=1; return; fi
    for f in "$p"/*.bin "$p"/*.json; do
        b="$(basename "$f")"; n=$((n + 1))
        if ! cmp -s "$f" "$r/$b"; then
            if [ "${b##*.}" = json ] && [ -f "$r/$b" ] && python3 -I -c "$FIELDS" "$f" "$r/$b" > /dev/null; then
                note="$note; $b: same table values, other bytes differ"
            else
                bad="$bad $b"
            fi
        fi
    done
    for f in "$r"/*.bin "$r"/*.json; do
        [ -e "$p/$(basename "$f")" ] || bad="$bad $(basename "$f")(only-from-rust)"
    done
    # the printed report is told apart, not counted as a failure of the case
    same_report "$name" || note="$note; report text differs"
    if [ -z "$bad" ]; then
        echo "$name: identical ($n files)$note"
    else
        echo "$name: DIFFERS:$bad$note"; fail=1
    fi
}

xfail=0
xcompare() {
    local name="$1" p="$V/py/$1" r="$V/rs/$1" f rel n=0 bad=""
    local pe re
    pe="$(cat "$p/.exit" 2>/dev/null)"; re="$(cat "$r/.exit" 2>/dev/null)"
    [ -n "$pe" ] && [ "$pe" = "$re" ] || bad="$bad exit-code(python:${pe:-none},rust:${re:-none})"
    same_report "$name" || bad="$bad report"
    if [ -d "$p/out" ] || [ -d "$r/out" ]; then
        if ! diff -q <(cd "$p/out" 2>/dev/null && find . -type f | sort) <(cd "$r/out" 2>/dev/null && find . -type f | sort) > /dev/null; then
            bad="$bad file-list"
        fi
        while IFS= read -r -d '' f; do
            rel="${f#"$p/out/"}"; n=$((n + 1))
            if [ "${rel##*.}" = lua ]; then     # the script holds the path of its folder
                diff -q <(sed "s#$p#OUT#g" "$f") <(sed "s#$r#OUT#g" "$r/out/$rel" 2>/dev/null) > /dev/null || bad="$bad $rel"
            elif [ "${rel##*.}" = zip ]; then   # member by member: the container bytes may differ
                python3 -I -c "$ZIPS" "$f" "$r/out/$rel" 2>/dev/null || bad="$bad $rel"
            else
                cmp -s "$f" "$r/out/$rel" || bad="$bad $rel"
            fi
        done < <(find "$p/out" -type f -print0 2>/dev/null)
    fi
    if [ -z "$bad" ]; then
        echo "$name: identical (exit code $pe, report, $n files)"
    else
        echo "$name: DIFFERS:$bad"; xfail=1
    fi
}

for c in "${CASES1[@]}" "${CASES2[@]}"; do compare "$c"; done
total=$(( ${#CASES1[@]} + ${#CASES2[@]} ))
if [ $fail = 0 ]; then echo "all $total cases identical"; else echo "SOME CASES DIFFER"; fi

extras py list
echo "extras:"
for c in "${EXTRAS[@]}"; do xcompare "$c"; done
n=0; bad=""
for f in "$HERE"/patches/*.json; do
    n=$((n + 1)); cmp -s "$f" "$PATCHES/$(basename "$f")" || bad="$bad $(basename "$f")"
done
if [ -z "$bad" ] && [ $n = 10 ]; then
    echo "the patch files built into the Rust tool: the same bytes as the Python tool's ($n files)"
else
    echo "the patch files built into the Rust tool: DIFFER:$bad ($n files)"; xfail=1
fi
if [ $xfail = 0 ]; then echo "all ${#EXTRAS[@]} extras identical"; else echo "SOME EXTRAS DIFFER"; fi

# to-darksoft and copy-bank: the report and the exit code of every step, and the files of the copies after it
pfail=0
if [ $HAVE_PACK = 1 ]; then
    echo "to-darksoft and copy-bank, each tool on its own two copies of the pack:"
    copy=COPY src=SRC pack_steps name_step
    sums "$PACK" > "$ST/pack-after.sums"
    nfiles=$(wc -l < "$ST/pack-before.sums")
    if [ -s "$ST/py-0.sums" ] && cmp -s "$ST/py-0.sums" "$ST/rs-0.sums" && [ "$(wc -l < "$ST/rs-0.sums")" = $((2 * nfiles)) ]; then
        echo "copies made: each of the four holds the pack's $nfiles files, same bytes"
    else
        echo "copies made: NOT THE SAME AS THE PACK"; pfail=1
    fi
    k=0
    for c in "${PACKSTEPS[@]}"; do
        k=$((k + 1)); bad=""; what=""
        pe="$(cat "$V/py/$c/.exit" 2>/dev/null)"; re="$(cat "$V/rs/$c/.exit" 2>/dev/null)"
        [ -n "$pe" ] && [ "$pe" = "$re" ] || bad="$bad exit-code(python:${pe:-none},rust:${re:-none})"
        same_report "$c" || bad="$bad report"
        if [ -s "$ST/py-$k.sums" ] && cmp -s "$ST/py-$k.sums" "$ST/rs-$k.sums"; then
            what="both tools' copies are the same bytes ($((2 * nfiles)) files)"
        else
            bad="$bad pack-files"
        fi
        case "$c" in
        *dryrun* | error-*)             # nothing may have been written
            [ "$c" = "${c#error-}" ] || [ "$pe" != 0 ] || bad="$bad no-error"
            if cmp -s "$ST/py-$k.sums" "$ST/py-$((k - 1)).sums" && cmp -s "$ST/rs-$k.sums" "$ST/rs-$((k - 1)).sums"; then
                what="$what, unchanged by this step"
            else
                bad="$bad copy-was-changed"
            fi ;;
        *)                              # something must have been written
            [ "$pe" = 0 ] || bad="$bad failed"
            cmp -s "$ST/rs-$k.sums" "$ST/rs-$((k - 1)).sums" && bad="$bad nothing-was-written" ;;
        esac
        if [ $k = 2 ]; then
            for t in py rs; do
                if [ -s "$ST/$t-2.banks" ] && ! grep -v ' bank 7$' "$ST/$t-2.banks" > /dev/null; then :; else bad="$bad other-banks-changed($t)"; fi
            done
            what="$what; against the pack only bank 7 differs ($(wc -l < "$ST/rs-2.banks") of $((nfiles * 8)) bank slices)"
        fi
        if [ -z "$bad" ]; then
            echo "$c: identical (exit code $pe, report); $what"
        else
            echo "$c: DIFFERS:$bad"; pfail=1
        fi
    done
    # slots --write: the report, the exit code, and every file of the new pack and of its NOS files
    echo "slots, a new pack made by each tool in a folder of its own:"
    slot_runs py list
    sfail=0
    for c in "${SLOTCASES[@]}"; do
        bad=""
        pe="$(cat "$V/py/$c/.exit" 2>/dev/null)"; re="$(cat "$V/rs/$c/.exit" 2>/dev/null)"
        [ "$pe" = 0 ] && [ "$re" = 0 ] || bad="$bad exit-code(python:${pe:-none},rust:${re:-none})"
        # the two reports, with each tool's own folder names made the same (nothing else is changed)
        if ! diff -q <(sed -e "s#$V/slots-py#NEWPACK#g" "$V/py/$c/report.txt" 2>/dev/null) \
                     <(sed -e "s#$V/slots-rs#NEWPACK#g" "$V/rs/$c/report.txt" 2>/dev/null) > /dev/null \
            || [ ! -f "$V/py/$c/report.txt" ] || [ ! -f "$V/rs/$c/report.txt" ]; then
            bad="$bad report"
        fi
        n=$(wc -l < "$V/rs/$c/files.sums" 2>/dev/null)
        [ -s "$V/py/$c/files.sums" ] && cmp -s "$V/py/$c/files.sums" "$V/rs/$c/files.sums" || bad="$bad files"
        if [ -z "$bad" ]; then
            echo "$c: identical (exit code $pe, report); the new pack and its NOS files are the same bytes ($n files)"
        else
            echo "$c: DIFFERS:$bad"; sfail=1; pfail=1
        fi
    done
    if [ $sfail = 0 ]; then
        echo "all ${#SLOTCASES[@]} new packs identical; they are deleted"
    else
        echo "SOME NEW PACKS DIFFER (see the reports and files.sums in $V/py and $V/rs)"
    fi
    if cmp -s "$ST/pack-before.sums" "$ST/pack-after.sums"; then
        echo "the pack itself ($PACK): untouched, $nfiles files with the same SHA-256 before and after"
    else
        echo "THE PACK ITSELF CHANGED: $PACK"; pfail=1
    fi
    if [ $pfail = 0 ]; then
        rm -rf "$V/pack-py" "$V/pack-rs" "$V/pack-py-src" "$V/pack-rs-src"
        echo "all ${#PACKSTEPS[@]} pack steps identical; the pack copies are deleted"
    else
        echo "SOME PACK STEPS DIFFER (the Rust tool's copies are kept: $V/pack-rs, $V/pack-rs-src)"
    fi
fi
rm -f "$V/merged/sfiii3.zip"
[ $fail = 0 ] && [ $xfail = 0 ] && [ $pfail = 0 ]
