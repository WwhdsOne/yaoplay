#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
[[ ${MSYSTEM:-} == UCRT64 ]] || { echo "Run from MSYS2 UCRT64" >&2; exit 1; }
export RUSTUP_TOOLCHAIN=stable-x86_64-pc-windows-gnu
export CC="$(cygpath -m "$MINGW_PREFIX/bin/gcc.exe")" AR="$(cygpath -m "$MINGW_PREFIX/bin/ar.exe")"
export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER="$CC"
# Keep CMake and archive extraction in the UCRT64 shell before entering Cargo.
bash native/build.sh
cargo build --locked --release
