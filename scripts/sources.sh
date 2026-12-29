#!/usr/bin/env bash
# Run from the commit that will be tagged for release.
set -euo pipefail
cd "$(dirname "$0")/.."
out=target/release
mkdir -p "$out" target/chiaki
version=$(cargo pkgid | sed 's/^.*[#@]//')
name="YaoPlay-v$version-sources"
stage=$(mktemp -d "$out/src.XXXXXX")
trap 'rm -rf "$stage"' EXIT
root="$stage/$name"
mkdir -p "$root/.cargo" "$root/target/chiaki"
git archive HEAD | tar -xf - -C "$root"
cargo vendor --locked --versioned-dirs "$root/vendor" | sed 's|^directory = .*|directory = "vendor"|' > "$root/.cargo/config.toml"
rev=$(sed -n 's/^rev=//p' native/build.sh)
while read -r project commit sha; do
    archive="target/chiaki/$commit.tar.gz"
    if [[ ! -f "$archive" ]]; then
        curl -fsSL --retry 3 "https://codeload.github.com/$project/tar.gz/$commit" -o "$archive"
    fi
    echo "$sha  $archive" | shasum -a 256 --check --status
    cp "$archive" "$root/target/chiaki/"
done < <(awk '/^ *fetch / {print $2,$3,$4}' native/build.sh | sed "s/\"\\\$rev\"/$rev/")
(cd "$root" && cargo metadata --offline --locked --format-version 1 >/dev/null)
owner=(--uid 0 --gid 0 --uname root --gname root)
if [[ "$OSTYPE" == linux* ]]; then owner=(--owner=0 --group=0); fi
COPYFILE_DISABLE=1 tar "${owner[@]}" -czf "$out/$name.tar.gz" -C "$stage" "$name"
