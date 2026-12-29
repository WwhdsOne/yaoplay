#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
python3 - <<'PY'
import json, pathlib, re
catalog = json.loads(pathlib.Path("ui/player.json").read_text(encoding="utf8"))
keys = set(re.findall(r'yao_text\("([^"]+)"\)', pathlib.Path("native/player.c").read_text(encoding="utf8")))
assert catalog.keys() == keys, catalog.keys() ^ keys
for key, values in catalog.items():
    assert len(values) == 8 and all(0 < len(v.encode()) <= 220 for v in values), key
PY
out=target/chiaki
[[ -f "$out/flags" && -f "$out/libchiaki.a" ]] || bash native/build.sh

flags=()
while IFS= read -r flag; do flags+=("$flag"); done < "$out/flags"
opts=(-g -fsanitize=address,undefined -fno-sanitize-recover=all)
if [[ ${1:-} == --bench ]]; then opts=(-O2); fi
cc -std=gnu17 -Wall -Wextra "${opts[@]}" \
    -I"$out/include" tests/player.c "$out/src/lib/src/ffmpegdecoder.c" \
    "${flags[@]}" -framework CoreServices $(pkg-config --cflags --libs sdl2 libavformat libavcodec libavutil) \
    -o "$out/check-player"

# Homebrew's SDL2 compatibility library loads SDL3 dynamically under ASan.
export DYLD_FALLBACK_LIBRARY_PATH="$(brew --prefix)/lib${DYLD_FALLBACK_LIBRARY_PATH:+:$DYLD_FALLBACK_LIBRARY_PATH}"
ffmpeg -v error -f lavfi -i testsrc2=size=1920x1080:rate=60 -frames:v 240 -c:v libx264 \
    -preset veryfast -tune zerolatency -g 60 -b:v 15M -maxrate 15M -bufsize 1M -pix_fmt yuv420p -f h264 - |
    SDL_VIDEODRIVER=dummy SDL_AUDIODRIVER=dummy SDL_JOYSTICK_ALLOW_BACKGROUND_EVENTS=1 "$out/check-player"
