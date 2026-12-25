"""Stops if a Windows program is not fit to be given away.

    python scripts/check_exe.py window|console PROGRAM [FOLDER...]

It must only need libraries that every Windows 10 has and look for them only there, not name
the folders it was built in, and open a console window only if it is a console program.
"""

import re
import struct
import sys

# Part of every Windows 10 and later. The Visual C++ runtime (vcruntime140.dll) is not.
WINDOWS = set(
    """advapi32 avrt bcrypt bcryptprimitives cfgmgr32 combase crypt32 cryptnet d3d12 d3dcompiler_47 dcomp dinput8
    dwmapi dwrite dxgi gdi32 hid imm32 iphlpapi kernel32 mmdevapi ncrypt ntdll ole32 oleaut32 opengl32 pdh powrprof
    propsys psapi secur32 setupapi shcore shell32 shlwapi uiautomationcore user32 userenv uxtheme version winmm ws2_32""".split()
)


def imports(data):
    """The subsystem, where Windows looks for libraries, and the names of all that the program needs,
    those loaded late too."""
    pe = struct.unpack_from("<I", data, 0x3C)[0]
    assert data[pe : pe + 4] == b"PE\0\0", "not a Windows program"
    sections, optional = struct.unpack_from("<H", data, pe + 6)[0], struct.unpack_from("<H", data, pe + 20)[0]
    head = pe + 24
    assert struct.unpack_from("<H", data, head)[0] == 0x20B, "not a 64 bit program"
    subsystem = struct.unpack_from("<H", data, head + 68)[0]
    table = [struct.unpack_from("<IIII", data, head + optional + 40 * i + 8) for i in range(sections)]

    def place(address):
        for size, start, raw_size, raw in table:
            if start <= address < start + max(size, raw_size):
                return raw + address - start
        raise ValueError("an address outside of the program")

    # DependentLoadFlags, in the table of how to load it.
    load = struct.unpack_from("<I", data, head + 112 + 8 * 10)[0]
    where = struct.unpack_from("<H", data, place(load) + 78)[0] if load else 0

    names = []
    # Which directory, the size of an entry, and where in it the name is.
    for which, size, name in ((1, 20, 12), (13, 32, 4)):
        start = struct.unpack_from("<I", data, head + 112 + 8 * which)[0]
        at = place(start) if start else None
        while at is not None:
            address = struct.unpack_from("<I", data, at + name)[0]
            if not address:
                break
            text = place(address)
            names.append(data[text : data.index(b"\0", text)].decode().lower())
            at += size
    return subsystem, where, names


def main():
    kind, path, *folders = sys.argv[1:]
    data = open(path, "rb").read()
    subsystem, where, names = imports(data)
    problems = []
    if subsystem != {"window": 2, "console": 3}[kind]:
        problems.append(f"it is not a {kind} program")
    # Only the folder of Windows itself: LOAD_LIBRARY_SEARCH_SYSTEM32.
    if where != 0x800:
        problems.append("it looks for libraries in its own folder")
    for name in names:
        if name.startswith("api-ms-win-crt-"):
            problems.append(f"the C runtime is not linked in: {name}")
        elif name.removesuffix(".dll") not in WINDOWS and not name.startswith("api-ms-win-"):
            problems.append(f"it needs {name}")
    lower = data.lower()
    for folder in folders:
        folder = folder.lower()
        for text in {folder, folder.replace("\\", "/"), folder.replace("\\", "\\\\")}:
            for code in ("utf-8", "utf-16-le"):
                for found in list(re.finditer(re.escape(text.encode(code)), lower))[:5]:
                    near = data[max(0, found.start() - 20) : found.end() + 120]
                    problems.append(f"it names a folder: {near!r}")
    print("needs", " ".join(sorted(names)))
    for problem in problems:
        print("PROBLEM:", problem)
    sys.exit(1 if problems else 0)


main()
