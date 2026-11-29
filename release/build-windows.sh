#!/usr/bin/env bash
# release/build-windows.sh: the Windows executable, cross-built on Linux.
#
# Needs: the Rust target (rustup target add x86_64-pc-windows-msvc), lld-link (LLVM's linker; "lld" in most
# distributions), and the Microsoft C runtime and Windows SDK import libraries as the tool "xwin" unpacks them
# (https://github.com/Jake-Shadle/xwin: `xwin --accept-license splat --output <folder>`). XWIN_SYSROOT names that
# folder (the one with crt/ and sdk/ in it). The C runtime is linked in, so the .exe needs nothing installed.
# The result is target/x86_64-pc-windows-msvc/release/cps3table.exe. One build job set (-j 4), at low priority.
set -eu
cd "$(dirname "$0")/.."
: "${XWIN_SYSROOT:?set XWIN_SYSROOT to the xwin output folder (it holds crt/ and sdk/)}"
sep=$'\x1f'
flags="-Lnative=$XWIN_SYSROOT/crt/lib/x86_64${sep}-Lnative=$XWIN_SYSROOT/sdk/lib/um/x86_64"
flags="$flags${sep}-Lnative=$XWIN_SYSROOT/sdk/lib/ucrt/x86_64${sep}-Ctarget-feature=+crt-static"
CARGO_ENCODED_RUSTFLAGS="$flags" CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_LINKER=lld-link \
  nice -n 19 cargo build --release -j 4 --target x86_64-pc-windows-msvc
ls -la target/x86_64-pc-windows-msvc/release/cps3table.exe
