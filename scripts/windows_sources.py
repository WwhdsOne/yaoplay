"""List exact MSYS2 source archives for the DLL versions in the portable build."""
import re
import sys
from zipfile import ZipFile

# MSYS2 split packages whose source archive has a different name.
base = dict.fromkeys(("cc-libs", "libgcc", "libgfortran", "libgomp", "libquadmath", "libstdc++"), "gcc")
base.update({"gettext-runtime": "gettext", "libwinpthread": "winpthreads", "libx264": "x264"})
with ZipFile(sys.argv[1]) as archive:
    lines = archive.read("Licenses/msys2/Packages.txt").decode().splitlines()

sources = set()
for line in lines:
    if not line.startswith("mingw-w64-ucrt-x86_64-"):
        continue
    pkg, version = line.removeprefix("mingw-w64-ucrt-x86_64-").split()
    file = f"mingw-w64-{base.get(pkg, pkg)}-{version.split(':')[-1]}.src.tar.zst"
    if not re.fullmatch(r"[a-zA-Z0-9._+~-]+", file):
        raise ValueError(file)
    sources.add("https://repo.msys2.org/mingw/sources/" + file)
if not sources:
    raise ValueError("No packaged DLLs")
print("\n".join(sorted(sources)))
