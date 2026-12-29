"""Collect the macOS release's dynamic library sources from its bundled Homebrew metadata."""
import gzip
import hashlib
import json
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tarfile
import tempfile

brew = Path(sys.argv[1])
pins = json.loads(Path(__file__).with_name("macos-patches.json").read_text())
version = re.search(r'^version = "([\d.]+)"', Path("Cargo.toml").read_text(), re.M)[1]
name = f"YaoPlay-v{version}-macos-dependencies"
out = Path("target/release")
cache = Path("target/sources-mac/cache")
out.mkdir(parents=True, exist_ok=True)
cache.mkdir(parents=True, exist_ok=True)


def sources():
    files = sorted(brew.glob("*/source.json"))
    if not files or any(p.is_symlink() for p in brew.rglob("*")):
        raise SystemExit("Expected a Homebrew notices directory without symlinks")
    for path in files:
        meta = json.loads(path.read_text())
        package = path.parent.name
        url = meta["downloadLocation"]
        formula = path.with_name(package + ".rb").read_text()
        entry = dict(package=package, version=meta["homebrewVersion"], upstream=url)
        mirrors = re.findall(r'^  mirror "(https://[^"]+)"', formula, re.M)
        if package == "x264":
            # The mirror's 270 files were compared with the upstream Git export at this revision.
            pin = meta["revision"]
            if pin != "b35605ace3ddf7c1a5d67a2eb553f034aef41d55":
                raise SystemExit("Verify the new x264 commit before updating the mirror checksum")
            entry["git_commit"] = pin
            sha = "cd71a7515b0e9a012e1ac9b1f8415bebcaf6fc97d4db32286642ac4c0fbe24f9"
            urls = ["https://codeload.github.com/mirror/x264/tar.gz/" + pin]
            filename = f"x264-{pin}.tar.gz"
        else:
            pin = sha = next(c["checksumValue"] for c in meta["checksums"] if c["algorithm"] == "SHA256")
            urls = [url, *mirrors]
            filename = package + "-" + url.rsplit("/", 1)[-1]
        if package != meta["name"] or pin not in formula or url not in formula:
            raise SystemExit(f"Source metadata differs from the installed formula for {package}")
        yield dict(entry, path="sources/" + filename, urls=urls, sha256=sha)

    formula = (brew / "libssh2/libssh2.rb").read_text()
    for block in re.findall(r"^  patch do\n(.*?)^  end", formula, re.M | re.S):
        if match := re.search(r'file "([^"]+)"', block):
            path = match[1]
            url = f"https://raw.githubusercontent.com/Homebrew/homebrew-core/{pins['homebrew_core']}/{path}"
            sha = pins["sha256"][path]
        else:
            url = re.search(r'url "([^"]+)"', block)[1]
            sha = re.search(r'sha256 "([a-f0-9]{64})"', block)[1]
            path = "Patches/libssh2/" + url.split("?")[0].rsplit("/", 1)[-1]
        yield dict(package="libssh2 patch", path=path, urls=[url], sha256=sha)


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def fetch(item):
    sha = item["sha256"]
    if not re.fullmatch("[a-f0-9]{64}", sha) or not re.fullmatch(r"(sources|Patches/libssh2)/[\w@.+-]+", item["path"]):
        raise ValueError(item["path"])
    target = root / item["path"]
    target.parent.mkdir(exist_ok=True, parents=True)
    saved = cache / sha
    if saved.is_file() and digest(saved) == sha:
        shutil.copyfile(saved, target)
        return True
    for url in item["urls"]:
        result = subprocess.run([
            "curl", "-q", "-fsSL", "--proto", "=https", "--connect-timeout", "15", "--max-time", "240",
            "--retry", "2", "--retry-all-errors", "--retry-max-time", "300", "-o", target, "--", url,
        ])
        if result.returncode == 0 and digest(target) == sha:
            shutil.copyfile(target, saved)
            return True
        target.unlink(missing_ok=True)
    print(f"::warning::Download or SHA-256 verification failed for {item['path']}", flush=True)
    return False


with tempfile.TemporaryDirectory(dir=out) as work:
    root = Path(work) / name
    items = list(sources())
    if len(items) != 36 or len({i["path"] for i in items}) != len(items):
        raise SystemExit("Expected 24 source archives and 12 libssh2 patches for this release")
    shutil.copytree(brew, root / "Homebrew")
    with ThreadPoolExecutor(6) as pool:
        for item, ok in zip(items, pool.map(fetch, items)):
            item["included"] = ok
    missing = [i for i in items if not i["included"]]
    (root / "manifest.json").write_text(json.dumps(items, indent=2) + "\n")
    if missing:
        (root / "MISSING.txt").write_text("\n".join(
            f"{i['path']}\nSHA-256 {i['sha256']}\n" + "\n".join(i["urls"]) + "\n" for i in missing))
    status = f"{len(items)-len(missing)} of {len(items)} verified downloads included."
    print(status)
    (root / "README.txt").write_text(
        f"{name}\n{status}\n" + ("See MISSING.txt for unavailable files.\n" if missing else "") +
        "manifest.json lists source versions, URLs, SHA-256 hashes and inclusion status.\n"
        "For a missing file, download from a listed URL, verify its SHA-256 and save at the specified path.\n"
        "Homebrew/ contains build formulae, source records and notices from the macOS application.\n"
        "The x264 archive is a verified mirror of the Git commit listed in manifest.json.\n"
        "Run shasum -a 256 -c SHA256SUMS to check the included files.\n")
    files = sorted(p for p in root.rglob("*") if p.is_file())
    checks = root / "SHA256SUMS"
    checks.write_text("".join(f"{digest(p)}  {p.relative_to(root)}\n" for p in files))
    archive = Path(work) / (name + ".tar.gz")
    with gzip.GzipFile(archive, "wb", compresslevel=1, mtime=0) as stream, tarfile.open(fileobj=stream, mode="w|") as tar:
        for path in [*files, checks]:
            info = tarfile.TarInfo(str(path.relative_to(work)))
            info.size = path.stat().st_size
            with path.open("rb") as source:
                tar.addfile(info, source)
    print(archive.replace(out / archive.name))
