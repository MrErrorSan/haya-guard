#!/usr/bin/env bash
# Runs cargo for Windows from WSL (this PC has no MSVC). Usage from Git Bash: engine/tools/cargo.sh test
set -e
crate=${CRATE:-engine}
repo=$(cd "$(dirname "$0")/../.." && pwd -W | sed -E 's|^([A-Za-z]):|/mnt/\L\1|')
sub=$1; shift
MSYS_NO_PATHCONV=1 exec wsl.exe -d Ubuntu-24.04 -u root -- bash -lc \
  ". ~/.cargo/env; cd '$repo/$crate' && CARGO_TARGET_DIR=/root/haya-$crate-target cargo $sub --target x86_64-pc-windows-gnu $*"
