#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
[[ ${MSYSTEM:-} == UCRT64 ]] || { echo "Run from MSYS2 UCRT64" >&2; exit 1; }
export RUSTUP_TOOLCHAIN=stable-x86_64-pc-windows-gnu
# Windows resolves System32's WSL launcher before PATH for an unqualified bash.exe.
export YAOPLAY_BASH="$(cygpath -m /usr/bin/bash.exe)"
export CC="$(cygpath -m "$MINGW_PREFIX/bin/gcc.exe")" AR="$(cygpath -m "$MINGW_PREFIX/bin/ar.exe")"
export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER="$CC"
cargo build --locked --release
