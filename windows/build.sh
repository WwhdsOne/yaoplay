#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
[[ ${MSYSTEM:-} == UCRT64 ]] || { echo "Run from MSYS2 UCRT64" >&2; exit 1; }
export RUSTUP_TOOLCHAIN=stable-x86_64-pc-windows-gnu
export CC=gcc AR=ar CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=gcc
cargo build --locked --release
