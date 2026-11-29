#!/usr/bin/env bash
# release/build-linux.sh: the Linux executable, built in an Ubuntu 20.04 container (release/Dockerfile) so that it
# needs no glibc newer than 2.31. Needs docker. The source is mounted read-only; the result is
# target/linux-portable/release/cps3table. At most four CPUs, at low priority.
set -eu
cd "$(dirname "$0")/.."
docker build -q -t cps3tool-linux-build release
mkdir -p target/linux-portable target/linux-portable-cargo
docker run --rm --cpus 4 --cpu-shares 2 --user "$(id -u):$(id -g)" \
  -v "$PWD":/src:ro -v "$PWD/target/linux-portable":/out -v "$PWD/target/linux-portable-cargo":/cargo-home \
  -e CARGO_TARGET_DIR=/out -e CARGO_HOME=/cargo-home -e RUSTUP_HOME=/opt/rustup -e HOME=/tmp \
  cps3tool-linux-build /opt/cargo/bin/cargo build --release -j 4 --locked
ls -la target/linux-portable/release/cps3table
objdump -T target/linux-portable/release/cps3table | grep -o 'GLIBC_[0-9.]*' | sort -V | uniq | tail -1
