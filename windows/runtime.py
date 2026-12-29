"""Bundle only the UCRT64 runtime libraries loaded by YaoPlay, with MSYS2 notices."""
import re
import shutil
import subprocess
import sys
from pathlib import Path

dest, prefix = map(Path, sys.argv[1:])
available = {dll.name.lower(): dll for dll in (prefix / "bin").glob("*.dll")}
pending = [dest / "YaoPlay.exe", dest / "WebView2Loader.dll"]
copied = set()
while pending:
    binary = pending.pop()
    info = subprocess.check_output(["objdump", "-p", binary], encoding="utf-8", errors="replace")
    names = re.findall(r"DLL Name:\s*([^\r\n]+)", info)
    if not names:
        raise RuntimeError(f"No imports found for {binary}")
    # SDL2-compat loads SDL3 at runtime, so it is absent from its PE import table.
    if binary.name.lower() == "sdl2.dll":
        names.append("SDL3.dll")
    for name in names:
        dll = available.get(name.strip().lower())
        if dll and dll not in copied:
            copied.add(dll)
            shutil.copyfile(dll, dest / dll.name)
            pending.append(dll)

licenses = dest / "Licenses" / "msys2"
licenses.mkdir()
packages = set(subprocess.check_output(
    ["pacman", "-Qqo", *("/ucrt64/bin/" + f.name for f in copied)], text=True
).splitlines())
versions = subprocess.check_output(["pacman", "-Q", *sorted(packages)], text=True)
(licenses / "Packages.txt").write_text(
    "https://packages.msys2.org/\nhttps://repo.msys2.org/mingw/sources/\n" + versions,
    encoding="utf-8",
)
paths = subprocess.check_output(["pacman", "-Ql", *sorted(packages)], text=True)
for line in paths.splitlines():
    owner, _, path = line.partition(" /ucrt64/share/licenses/")
    if path and (prefix / "share/licenses" / path).is_file():
        target = licenses / owner / path
        target.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(prefix / "share/licenses" / path, target)
print(f"Bundled {len(copied)} DLLs from {len(packages)} MSYS2 packages")
