#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
out="$PWD/target/chiaki"
src="$out/src"
build="$out/build"
rev=def191b43e20712294dea77eab97b6696a145924
hash=(shasum -a 256)
if [[ ${MSYSTEM:-} == UCRT64 ]]; then hash=(sha256sum); fi

fetch() {
    local file="$out/$2.tar.gz" dir="${4:-$src/third-party/${1##*/}}"
    if [[ ! -e "$file" ]]; then
        curl -fsSL --retry 3 "https://codeload.github.com/$1/tar.gz/$2" -o "$file.part"
        mv "$file.part" "$file"
    fi
    if ! echo "$3  $file" | "${hash[@]}" --check --status; then
        rm "$file"
        echo "Checksum mismatch for $1" >&2
        exit 1
    fi
    if [[ ! -e "$dir/.$2" ]]; then
        mkdir -p "$dir"
        # Avoid drive-letter parsing and unneeded symlinks on Windows.
        tar -xzf - -C "$dir" --strip-components=1 --exclude='*/switch/*' --exclude='*/spm_headers/*' < "$file"
        touch "$dir/.$2"
    fi
}

# Prefer the local commit without touching upstream's working tree or submodules.
mkdir -p "$src"
if [[ ! -e "$src/.$rev" ]]; then
    if git -C ../chiaki-ng cat-file -e "$rev^{commit}" 2>/dev/null; then
        git -C ../chiaki-ng archive "$rev" CMakeLists.txt cmake lib third-party/CMakeLists.txt | tar -xf - -C "$src"
        touch "$src/.$rev"
    else
        fetch chiaki-ng/chiaki-ng "$rev" 1fb88c916aebc4ead3033ccc8aa500e28ec64fb33a39b3711d56917339b4c37b "$src"
    fi
fi

fetch nanopb/nanopb 160d4f09e5fabb2b66aa2dea32d4f38ace2c4b3f 3916241f10ae420ad1504246cfb98ab26c41a877e0c3a2f5dde6a99f610942e1
fetch streetpea/jerasure 505ccb4bc69eee8d7ea40a6089a056b99671134f d9526bf52f338ee78ba6ba733fafc0321719344debd32e0746f437dd56a4fe43
fetch streetpea/gf-complete fa54a4670a5705c84abf6c24b92b0cd479625478 32937a9e949392b149e4a025901f5104d4a7ec9827887d6f4e1e70d583688f6f
if [[ ${MSYSTEM:-} == UCRT64 ]]; then
    prefix="$(cygpath -m "$MINGW_PREFIX")"
    python="$prefix/bin/python.exe"
    options=(-G Ninja -DCMAKE_PREFIX_PATH="$prefix" -DCHIAKI_LIB_MINIUPNPC_EXTERNAL_PROJECT=OFF)
else
    fetch miniupnp/miniupnp miniupnpc_2_2_8 3d0d49f761f09c1321ceb663d1b008825361d7bd242640c60ae467e82642502a
    brew_prefix="$(brew --prefix)"
    curl="$brew_prefix/opt/curl"
    openssl="$brew_prefix/opt/openssl@3"
    export PKG_CONFIG_PATH="$curl/lib/pkgconfig:$openssl/lib/pkgconfig:${PKG_CONFIG_PATH:-}"
    python="${PYTHON:-$(command -v python3)}"
    if ! "$python" -c 'import google.protobuf' 2>/dev/null; then
        python="$(dirname "$(command -v protoc)")/python3"
        "$python" -c 'import google.protobuf' || { echo 'Set PYTHON to a Python 3 interpreter with protobuf installed.' >&2; exit 1; }
    fi
    options=(-DCMAKE_PREFIX_PATH="$curl;$openssl;$brew_prefix" -DOPENSSL_ROOT_DIR="$openssl"
             -DOpus_INCLUDE_DIRS="$brew_prefix/opt/opus/include" -DCHIAKI_LIB_MINIUPNPC_EXTERNAL_PROJECT=ON
             -DFETCHCONTENT_SOURCE_DIR_MINIUPNPC="$src/third-party/miniupnp")
fi

cmake -S "$src" -B "$build" -DCMAKE_BUILD_TYPE=Release \
    -DCMAKE_POLICY_VERSION_MINIMUM=3.10 -DPYTHON_EXECUTABLE="$python" \
    "${options[@]}" \
    -DCHIAKI_ENABLE_{GUI,CLI,TESTS,STEAM_SHORTCUT,STEAMDECK_NATIVE,SETSU,SPEEX,PI_DECODER,FFMPEG_DECODER}=OFF \
    -DCHIAKI_USE_SYSTEM_{NANOPB,JERASURE}=OFF -DCHIAKI_USE_SYSTEM_CURL=ON \
    -DCHIAKI_LIB_ENABLE_OPUS=ON
cmake --build "$build" --target chiaki-lib --parallel "${NUM_JOBS:-4}"
grep -q '^#define CHIAKI_LIB_ENABLE_OPUS 1' "$build/lib/include/chiaki/config.h"

mkdir -p "$out/include"
cp -R "$src/lib/include/chiaki" "$out/include/"
cp "$build/lib/include/chiaki/config.h" "$out/include/chiaki/"
if [[ ${MSYSTEM:-} == UCRT64 ]]; then
    cp "$build"/{lib,third-party,third-party/nanopb}/*.a "$out/"
    printf '%s\n' "-Itarget/chiaki/include" "-I$prefix/include/SDL2" "-I$prefix/include" > "$out/cflags"
    printf '%s\n' "-L$(cygpath -m "$out")" "-L$prefix/lib" \
        -lchiaki -lprotobuf-nanopb -ljerasure -lgf_complete \
        -lopus -lcurl -lcrypto -ljson-c -levent -lminiupnpc -lSDL2 -lavcodec -lavutil \
        -lws2_32 -lbcrypt -liphlpapi -lcrypt32 > "$out/flags"
    printf '%s\n' '1 24 "windows/yaoplay.manifest"' '1 ICON "windows/yaoplay.ico"' \
        | windres -J rc -O coff -o "$out/app.o"
    exit
fi
/usr/bin/libtool -static -o "$out/libchiaki.a" "$build"/{lib,third-party,third-party/nanopb,_deps/miniupnpc-build}/*.a
echo "-I$out/include" > "$out/cflags"
{
    printf '%s\n' "-L$out" -lchiaki
    pkg-config --libs libcrypto opus libcurl json-c libevent | tr ' ' '\n' | sed '/^$/d'
} > "$out/flags"
