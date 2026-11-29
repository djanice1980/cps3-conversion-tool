#!/usr/bin/env bash
# release/package.sh: the two downloads of a release, from the executables build-linux.sh and build-windows.sh
# made, into dist/ (not in the repository), with their SHA-256 sums.
set -eu
cd "$(dirname "$0")/.."
ver=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
name="cps3-conversion-tool-$ver"
rm -rf dist && mkdir -p "dist/$name-linux-x86_64/docs" "dist/$name-windows-x86_64/docs"
for os in linux windows; do
  d="dist/$name-$os-x86_64"
  cp README.md LICENSE "$d/"
  cp -r docs/img "$d/docs/"
done
cp target/linux-portable/release/cps3table "dist/$name-linux-x86_64/"
cp target/x86_64-pc-windows-msvc/release/cps3table.exe "dist/$name-windows-x86_64/"
( cd dist && tar --owner=0 --group=0 --sort=name -czf "$name-linux-x86_64.tar.gz" "$name-linux-x86_64" \
  && python3 -c "
import shutil, sys
shutil.make_archive(sys.argv[1], 'zip', '.', sys.argv[1])" "$name-windows-x86_64" \
  && sha256sum "$name-linux-x86_64.tar.gz" "$name-windows-x86_64.zip" > SHA256SUMS.txt && cat SHA256SUMS.txt && ls -la *.tar.gz *.zip )
