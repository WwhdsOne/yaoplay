"""Collect the license notices for the target's Rust and statically linked libraries."""
import json
import shutil
import subprocess
import sys
from pathlib import Path

out = Path(sys.argv[1])
target = sys.argv[2]
third_party = Path("target/chiaki/src/third-party")
native = out / "native"
native.mkdir(parents=True, exist_ok=True)
shutil.copyfile("LICENSE", native / "chiaki-ng.txt")
for folder, license_name in [("nanopb", "LICENSE.txt"), ("jerasure", "COPYING"), ("gf-complete", "COPYING")]:
    shutil.copyfile(third_party / folder / license_name, native / (folder + ".txt"))
if target.endswith("darwin"):
    shutil.copyfile(third_party / "miniupnp/miniupnpc/LICENSE", native / "miniupnpc.txt")

metadata = json.loads(subprocess.check_output([
    "cargo", "metadata", "--locked", "--format-version=1", "--filter-platform", target
]))
notices = []
shared = set()
for pkg in sorted(metadata["packages"], key=lambda p: (p["name"], p["version"])):
    if pkg["source"] is None:
        continue
    name = pkg["name"]
    version = pkg["version"]
    root = Path(pkg["manifest_path"]).parent
    notices.append(f"{name} {version}    {pkg['license']}    https://crates.io/crates/{name}/{version}")
    files = sorted(f for f in root.iterdir() if f.is_file() and f.name.lower().startswith(
        ("license", "licence", "copying", "copyright", "notice")))
    if not files and name.startswith(("objc2", "dispatch2", "block2", "webview2-com")):
        shared.add("webview2-rs.txt" if name.startswith("webview2") else "objc2.md")
        continue
    for file in files:
        dest = out / "cargo" / f"{name}-{version}"
        dest.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(file, dest / file.name)
for file in shared:
    shutil.copyfile(Path("scripts/licenses") / file, out / file)
(out / "Rust.txt").write_text("\n".join(notices) + "\n", encoding="utf-8")
