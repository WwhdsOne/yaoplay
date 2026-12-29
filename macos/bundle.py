"""Relocate a Homebrew arm64 dependency tree, then check the extracted app in a clean process."""
import ctypes
import json
from pathlib import Path
import plistlib
import re
import shutil
import subprocess
import sys

contents = Path(sys.argv[1]).resolve() / "Contents"
main = contents / "MacOS/yaoplay"
libs = contents / "Frameworks"
notices = contents / "Resources/Licenses/Homebrew"
info = contents / "Info.plist"


def output(*args):
    return subprocess.check_output(args, text=True).strip()


def dependencies(path):
    lines = output("otool", "-L", path).splitlines()[1:]
    for line in lines:
        name = line.strip().split(" (compatibility version")[0]
        if not name.startswith(("/System/Library/", "/usr/lib/")):
            yield name


def build_info(path):
    if output("lipo", "-archs", path) != "arm64":
        raise SystemExit(f"Expected arm64 binary: {path}")
    commands = output("otool", "-l", path)
    version = re.search(r"\bminos ([\d.]+)", commands)[1]
    return tuple(map(int, version.split("."))), re.findall(r"\bpath (.+) \(offset", commands)


def license_files(package):
    name = package.parent.name
    dest = notices / name
    if dest.exists():
        return
    dest.mkdir(parents=True)
    spdx = json.loads((package / "sbom.spdx.json").read_text())["packages"][0]
    if spdx["name"] != name:
        raise SystemExit(f"Incorrect SPDX source for {name}")
    formula = package / ".brew" / (name + ".rb")
    shutil.copyfile(formula, dest / formula.name)
    files = [p for p in package.iterdir() if p.is_file() and
             p.name.upper().startswith(("LICENSE", "COPYING", "NOTICE", "AUTHORS", "PATENTS", "COPYRIGHT"))]
    if not any(p.name.upper().startswith(("COPYING", "LICENSE")) for p in files):
        raise SystemExit(f"Missing license for {name}")
    for path in files:
        shutil.copyfile(path, dest / path.name)
    # Git-based formulae (e.g. x264) pin a revision instead of an archive checksum.
    checksum = spdx["checksums"][0]["checksumValue"]
    if not checksum:
        spdx["revision"] = re.search(r'revision: "([a-f0-9]{40})"', formula.read_text())[1]
        del spdx["checksums"]
    spdx["homebrewVersion"] = package.name
    (dest / "source.json").write_text(json.dumps(spdx, indent=2) + "\n")


def bundle():
    libs.mkdir()
    cellar = Path(output("brew", "--cellar")).resolve()
    versions = []
    copied = {}

    def relocate(source):
        real = source.resolve(strict=True)
        if real in copied:
            return copied[real]
        dest = main
        edits = []
        if source != main:
            name, version, *_ = real.relative_to(cellar).parts
            license_files(cellar / name / version)
            dest = libs / source.name
            if dest.exists():
                raise SystemExit(f"Library name conflict: {dest.name}")
            shutil.copyfile(real, dest)
            dest.chmod(0o755)
            edits += ["-id", "@loader_path/" + dest.name]
        copied[real] = dest.name
        version, paths = build_info(real)
        versions.append(version)
        for path in paths:
            edits += ["-delete_rpath", path]
        for link in dependencies(real):
            lib = Path(link)
            if link.startswith(("@rpath/", "@loader_path/")):
                lib = real.parent / link.split("/", 1)[1]
            if lib.resolve() == real:  # LC_ID_DYLIB
                continue
            prefix = "@loader_path/../Frameworks/" if dest == main else "@loader_path/"
            edits += ["-change", link, prefix + relocate(lib)]
        subprocess.check_call(["codesign", "--remove-signature", dest])
        subprocess.check_call(["install_name_tool", *edits, dest])
        return dest.name

    relocate(main)
    # sdl2-compat dlopens this exact filename, so it is absent from otool -L.
    relocate(Path(output("brew", "--prefix", "sdl3")) / "lib/libSDL3.dylib")
    shutil.copyfile(Path(output("brew", "--repository")) / "LICENSE.txt", notices / "LICENSE.txt")
    metadata = plistlib.loads(info.read_bytes())
    metadata["LSMinimumSystemVersion"] = ".".join(map(str, max(versions)))
    info.write_bytes(plistlib.dumps(metadata))
    print(f"{len(copied) - 1} libraries, macOS {metadata['LSMinimumSystemVersion']}+")


def verify():
    for binary in [main, *libs.glob("*.dylib")]:
        if build_info(binary)[1]:
            raise SystemExit(f"Unexpected rpath: {binary.name}")
        for link in dependencies(binary):
            resolved = (binary.parent / link.removeprefix("@loader_path/")).resolve()
            if not link.startswith("@loader_path/") or resolved.parent != libs or not resolved.is_file():
                raise SystemExit(f"{binary.name} depends on {link}")
    for path in contents.rglob("*"):
        if path.is_file() and b"/Users/" in path.read_bytes():
            raise SystemExit(f"Private build path in {path.name}")
    # An invalid ID tests the executable's real load chain without contacting a console.
    result = subprocess.run([main, "--play", "missing"], capture_output=True, timeout=15)
    if result.returncode != 1 or not result.stdout.startswith(b"YaoPlay: "):
        raise SystemExit(f"Startup failed: {result.stderr!r}")
    sdl = ctypes.CDLL(str(next(libs.glob("libSDL2-*.dylib"))))
    version = (ctypes.c_ubyte * 3)()
    sdl.SDL_GetVersion(version)
    dyld = ctypes.CDLL(None)
    dyld._dyld_get_image_name.restype = ctypes.c_char_p
    loaded = [Path(dyld._dyld_get_image_name(i).decode()).resolve()
              for i in range(dyld._dyld_image_count())]
    if version[0] != 2 or libs / "libSDL3.dylib" not in loaded:
        raise SystemExit("SDL2 did not load the bundled SDL3")
    print("Verified self-contained arm64 app and runtime SDL3 path")


if sys.argv[2:] == ["--verify"]:
    verify()
else:
    bundle()
