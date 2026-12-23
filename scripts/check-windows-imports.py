#!/usr/bin/env python3
"""Fail if a shipped .exe or .dll needs a DLL that a clean Windows lacks.

GitHub's Windows runners have the Visual C++ runtime installed, so starting the
programs there does not notice a missing one. This reads the import tables
(normal and delay-loaded) instead. Folders are searched, including .zip files.

Usage: python scripts/check-windows-imports.py <file or folder>...
"""
import io
import struct
import sys
import zipfile
from pathlib import Path

# DLLs that are part of every Windows 10 and 11. A new, legitimate system DLL is
# added here; a runtime that needs its own installer (vcruntime*, msvcp*,
# concrt*, vcomp*, ucrtbased) never is.
SYSTEM = set("""
advapi32 avrt bcrypt bcryptprimitives cfgmgr32 combase comctl32 comdlg32 credui
crypt32 cryptbase d2d1 d3d11 d3d12 dbghelp dcomp dwmapi dwrite dxgi dxva2 gdi32
gdiplus hid imm32 iphlpapi kernel32 kernelbase mf mfplat mfreadwrite mmdevapi
mpr msimg32 mscoree msvcrt ncrypt netapi32 ntdll ole32 oleacc oleaut32 opengl32
pdh powrprof propsys psapi rpcrt4 secur32 setupapi shcore shell32 shlwapi
uiautomationcore user32 userenv uxtheme version winhttp wininet winmm winspool
wintrust wlanapi ws2_32 wtsapi32 xinput1_4
""".split())


def allowed(name):
    stem = name.lower().removesuffix(".dll").removesuffix(".drv")
    return stem in SYSTEM or stem.startswith(("api-ms-win-", "ext-ms-"))


def imports(data):
    """Names of the DLLs a PE image imports."""
    pe = struct.unpack_from("<I", data, 0x3C)[0]
    if data[:2] != b"MZ" or data[pe : pe + 4] != b"PE\0\0":
        raise ValueError("not a PE file")
    count = struct.unpack_from("<H", data, pe + 6)[0]
    optional = pe + 24
    table = optional + struct.unpack_from("<H", data, pe + 20)[0]
    directories = optional + (112 if struct.unpack_from("<H", data, optional)[0] == 0x20B else 96)
    sections = [struct.unpack_from("<IIII", data, table + 40 * i + 8) for i in range(count)]

    def offset(rva):
        for virtual_size, address, raw_size, raw in sections:
            if address <= rva < address + max(virtual_size, raw_size):
                return raw + rva - address
        raise ValueError(f"address {rva:#x} outside every section")

    names = []
    # (directory index, descriptor size, offset of the name field)
    for index, size, field in ((1, 20, 12), (13, 32, 4)):
        rva = struct.unpack_from("<I", data, directories + 8 * index)[0]
        if not rva:
            continue
        position = offset(rva)
        while name := struct.unpack_from("<I", data, position + field)[0]:
            start = offset(name)
            names.append(data[start : data.index(b"\0", start)].decode("ascii"))
            position += size
    return names


def images(path):
    """(label, bytes) of every program and library at `path`."""
    if path.is_dir():
        for child in sorted(path.rglob("*")):
            if child.is_file():
                yield from images(child)
    elif path.suffix.lower() in (".exe", ".dll"):
        yield str(path), path.read_bytes()
    elif path.suffix.lower() == ".zip":
        with zipfile.ZipFile(path) as archive:
            for name in archive.namelist():
                if name.lower().endswith((".exe", ".dll")):
                    yield f"{path}!{name}", archive.read(name)


def main(arguments):
    checked, failed = 0, 0
    for argument in arguments:
        path = Path(argument)
        if not path.exists():
            sys.exit(f"{path}: not found")
        for label, data in images(path):
            checked += 1
            # A library shipped next to the program is there on a clean system too.
            beside = {p.name.lower() for p in Path(label.split("!")[0]).parent.glob("*.dll")}
            missing = [n for n in imports(data) if not allowed(n) and n.lower() not in beside]
            if missing:
                failed += 1
                print(f"FAIL {label}: needs {', '.join(sorted(set(missing)))}")
    if not checked:
        sys.exit("No .exe or .dll found; nothing was checked.")
    print(f"Checked {checked} programs and libraries, {failed} with missing DLLs.")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
