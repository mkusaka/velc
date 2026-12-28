#!/usr/bin/env python3
"""Small ELF files that no linker writes, or seldom, under musl and velc.

Each one once passed the checks of velc and then ended the process, or shows
what must still work next to such a file. A program ends with status 42 when the
linker has done its work. musl dies of some files or goes on by luck: its result
is printed, and it has to be the same where the case says so.
"""
import argparse
import pathlib
import signal
import struct
import subprocess
import sys
import tempfile

HERE = pathlib.Path(__file__).resolve().parent
PAGE = 0x1000
CODE, INTERP, SYMS, STRINGS, HASH, RELA, DYN, DATA = 0x200, 0x280, 0x480, 0x600, 0x700, 0x800, 0x1000, 0x1800
LOAD, DYNAMIC, PATH, HEADERS, TLS, RELRO = 1, 2, 3, 6, 7, 0x6474E552
MACHINES = {
    62: dict(copy=5, glob=6, inblock=17, unknown=3, leave=bytes.fromhex("6a2a5f6a3c580f05"), back=b"\xc3"),
    183: dict(copy=1024, glob=1025, inblock=1029, unknown=3,
              leave=struct.pack("<III", 0xD2800540, 0xD2800BA8, 0xD4000001), back=struct.pack("<I", 0xD65F03C0)),
}
GLOBAL, WEAK, OBJECT, FUNCTION = 0x10, 0x20, 1, 2


def header(kind, flags, offset, vaddr, files, memory=None, align=PAGE):
    return struct.pack("<IIQQQQQQ", kind, flags, offset, vaddr, vaddr, files, files if memory is None else memory, align)


def symbol(name, info, section, value, size):
    return struct.pack("<IBBHQQ", name, info, 0, section, value, size)


def rela(offset, kind, index, addend=0):
    return struct.pack("<QQQ", offset, index << 32 | kind, addend)


class Files:
    """One segment with headers and tables, one with the dynamic section and data."""

    def __init__(self, place, machine, interpreter):
        self.place, self.machine, self.interpreter = place, machine, str(interpreter).encode() + b"\0"
        self.m = MACHINES[machine]

    def make(self, name, syms=(), relas=(), needed=(), tags=(), extra=(), first=5, second=6, loads=None, blobs=(),
             program=False, kind=3, table=64, size=3 * PAGE):
        strings, tagged = b"\0x\0slot\0", list(tags)
        for lib in needed:
            tagged.append((1, len(strings)))
            strings += lib.encode() + b"\0"
        headers = [header(LOAD, first, 0, 0, PAGE), header(LOAD, second, PAGE, PAGE, PAGE)] if loads is None else loads
        headers = headers + [header(DYNAMIC, second, DYN, DYN, 0x200, align=8)] + list(extra)
        if program:
            headers = [header(HEADERS, 4, table, table, 56 * (len(headers) + 2), align=8),
                       header(PATH, 4, INTERP, INTERP, len(self.interpreter), align=1)] + headers
        count = len(syms) + 1
        dynamic = tagged + [(4, HASH), (5, STRINGS), (6, SYMS), (10, len(strings)), (7, RELA), (8, 24 * len(relas)), (0, 0)]
        assert len(headers) <= 7 and len(self.interpreter) <= SYMS - INTERP and count <= 16 and len(relas) <= 80
        data = bytearray(size)
        data[:64] = b"\x7fELF\x02\x01\x01" + bytes(9) + struct.pack(
            "<HHIQQQIHHHHHH", kind, self.machine, 1, CODE, table, 0, 0, 64, 56, len(headers), 0, 0, 0)
        for at, part in [
            (table, b"".join(headers)), (CODE, self.m["leave"]), (CODE + 32, self.m["back"]), (INTERP, self.interpreter),
            (SYMS, bytes(24) + b"".join(syms)), (STRINGS, strings),
            (HASH, struct.pack(f"<{3 + count}I", 1, count, count - 1, *[max(i - 1, 0) for i in range(count)])),
            (RELA, b"".join(relas)), (DYN, b"".join(struct.pack("<QQ", *t) for t in dynamic)),
            (DATA, bytes(range(1, 80))), *blobs,
        ]:
            data[at:at + len(part)] = part
        path = self.place / name
        path.write_bytes(data)
        path.chmod(0o755)
        return path

    def slow(self, name, headers, count):
        """Many headers, and relocations into two segments in turn that come last."""
        table = PAGE
        relas = (table + 56 * headers + PAGE - 1) & -PAGE
        data = (relas + 24 * count + PAGE - 1) & -PAGE
        parts = ([header(LOAD, 4, 0, 0, data), header(DYNAMIC, 6, data, data, 0x200, align=8)]
                 + [header(0, 0, 0, 0, 0)] * (headers - 4)
                 + [header(LOAD, 6, data + i * PAGE, data + i * PAGE, PAGE) for i in (0, 1)])
        out = bytearray(data + 2 * PAGE)
        out[:64] = b"\x7fELF\x02\x01\x01" + bytes(9) + struct.pack(
            "<HHIQQQIHHHHHH", 3, self.machine, 1, 0, table, 0, 0, 64, 56, headers, 0, 0, 0)
        for at, part in [
            (table, b"".join(parts)), (STRINGS, b"\0x\0"), (HASH, struct.pack("<5I", 1, 2, 1, 0, 0)),
            (SYMS, bytes(24) + symbol(1, GLOBAL | OBJECT, 1, data + 0x800, 8)),
            (relas, b"".join(rela(data + 0x800 + PAGE * (i & 1), self.m["inblock"], 0) for i in range(count))),
            (data, b"".join(struct.pack("<QQ", *t) for t in [
                (4, HASH), (5, STRINGS), (6, SYMS), (10, 3), (7, relas), (8, 24 * count), (0, 0)])),
        ]:
            out[at:at + len(part)] = part
        path = self.place / name
        path.write_bytes(out)
        return path


def result(argv, limit=60):
    try:
        run = subprocess.run([str(a) for a in argv], stdout=subprocess.PIPE, stderr=subprocess.STDOUT, timeout=limit)
    except subprocess.TimeoutExpired:
        return "too slow", ""
    text = run.stdout.decode(errors="replace")
    return signal.Signals(-run.returncode).name if run.returncode < 0 else run.returncode, text


def cases(f, driver, checked):
    """Name, arguments behind the interpreter link or None, what velc answers, whether musl answers the same."""
    m = f.m
    lib = lambda name, *a, **k: f.make(f"lib{name}.so", *a, **k).name
    whole = symbol(1, GLOBAL | OBJECT, 1, DATA, 8)
    wants = lambda name, needed, **k: f.make(
        name, [symbol(1, GLOBAL | OBJECT, 1, DATA + 0x200, 8)], [rela(DATA + 0x200, m["copy"], 1)], needed,
        program=True, **k)
    good = lib("good", [whole])
    yield "a copied symbol", [wants("copy", [good])], 42, True

    # A weak import may stay without a definition, but there is nothing to copy.
    yield "a copy of nothing", [f.make(
        "nothing", [symbol(1, WEAK | OBJECT, 0, 0, 8)], [rela(DATA + 0x200, m["copy"], 1)], program=True)], 127, False
    yield "a copy of no bytes", [f.make(
        "empty", [symbol(1, WEAK | OBJECT, 0, 0, 0)], [rela(DATA + 0x200, m["copy"], 1)], program=True)], 42, True
    # A library that copies finds its own symbol.
    own = lib("own", [whole], [rela(DATA, m["copy"], 1)])
    yield "a copy onto itself", [f.make("onto", needed=[own], program=True)], 42, True
    if checked:
        over = lib("over", [symbol(1, GLOBAL | OBJECT, 1, DATA, 64), symbol(1, GLOBAL | OBJECT, 1, DATA + 8, 64)],
                   [rela(DATA + 8, m["copy"], 2)], blobs=[(HASH, struct.pack("<6I", 1, 3, 1, 0, 2, 0))])
    else:
        over = lib("over", [symbol(1, GLOBAL | OBJECT, 1, DATA, 64)], [rela(DATA + 8, m["copy"], 1)])
    yield "a copy that overlaps", [f.make("overlaps", needed=[over], program=True)], 127, False

    yield "a debugger's entry", [f.make("debug", tags=[(21, 0)], program=True)], 42, True
    yield "a debugger's entry that is read-only", [f.make("sealed", tags=[(21, 0)], second=4, program=True)], 42, False

    yield "a debugger's entry that is code", [f.make("code", tags=[(21, 0)], second=5, program=True)], 42, False

    missing = symbol(1, GLOBAL, 0, 0, 0)
    slot = symbol(3, GLOBAL | OBJECT, 1, DATA + 0x100, 8)
    late = [rela(DATA + 0x100, m["glob"], 1)]
    f.make("lazy.so", [missing, slot], late)
    f.make("lazy-relro.so", [missing, slot], late, extra=[header(RELRO, 4, DYN, DYN, PAGE, align=1)])
    yield "a late import", [driver, "late", f.place / "lazy.so", f.place / good, "open"], 0, True
    yield "a late import behind RELRO", [driver, "late", f.place / "lazy-relro.so", f.place / good, "sealed"], 0, False
    yield "an import that stays open", [driver, "early", f.place / "lazy-relro.so"], 0, True

    f.make("unknown.so", [whole], [rela(-16 & (1 << 64) - 1, m["unknown"], 0)])
    yield "an unknown relocation", [driver, "refused", f.place / "unknown.so", "unsupported relocation type"], 0, True

    # A file without these headers must not cost the memory for all of them.
    vast = bytearray((f.place / good).read_bytes())
    vast[54:58] = struct.pack("<HH", 0x8000, 0x8000)
    (f.place / "vast.so").write_bytes(vast)
    yield "a gigabyte of program headers", [driver, "refused", f.place / "vast.so", "Exec format error"], 0, True

    # Nothing asks a file to have its program headers in a segment.
    f.make("apart.so", [symbol(1, GLOBAL | FUNCTION, 1, CODE + 32, 4)], [rela(DATA + 0x310, m["glob"], 1)], table=3 * PAGE,
           size=4 * PAGE, tags=[(25, DATA + 0x310), (27, 8)])
    yield "program headers outside of the segments", [driver, "early", f.place / "apart.so"], 0, True

    listed = f.make("listed", program=True)
    yield "a listed program", [None, "--list", listed], 0, True
    if not checked:
        return

    far = symbol(1, GLOBAL | OBJECT, 1, 0x7000000, 8)
    # The copy would come from where the changed header says that there is a segment.
    lib("headers", [far], [rela(64 + 16, m["inblock"], 0, 0x7000000)], first=6)
    yield "relocated program headers", [wants("headers", ["libheaders.so"])], 127, False
    # The address and the place in the file differ in the page, so other bytes are at the address of the headers.
    lib("shifted", [far], loads=[header(LOAD, 6, 0, 0x100, 0xF00), header(LOAD, 6, PAGE, PAGE, PAGE)],
        blobs=[(0x140, header(LOAD, 7, 0, 0x7000000, PAGE))])
    yield "a segment beside its place", [wants("shifted", ["libshifted.so"])], 127, False
    # The segment has no bytes in the file, but the page in which it starts has to be cleared.
    empty = lambda name, offset: f.place / lib(name, loads=[
        header(LOAD, 4, 0, 0, PAGE), header(LOAD, 6, PAGE, PAGE, PAGE), header(LOAD, 6, offset, 2 * PAGE + 0x100, 0, PAGE)])
    yield "an empty segment in the last page", [driver, "early", empty("last", 2 * PAGE + 0x100)], 0, True
    yield "an empty segment behind the file", [driver, "refused", empty("behind", 3 * PAGE + 0x100), "Exec format error"], 0, False
    yield "a template longer than its memory", [f.make(
        "template", extra=[header(TLS, 4, 0, 0, PAGE, 8, 8)], program=True)], 127, False
    nowhere = f.make("nowhere", program=True, extra=[header(PATH, 4, INTERP, 0x6660000, 0x20, align=1)])
    yield "a listed program without a path", [None, "--list", nowhere], 1, False
    f.slow("slow.so", 60000, 200000)
    yield "many headers and relocations", [driver, "early", f.place / "slow.so"], 0, True


def main():
    cli = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    cli.add_argument("--cc", required=True)
    cli.add_argument("--musl", type=pathlib.Path, required=True, help="libc.so")
    cli.add_argument("--velc", type=pathlib.Path, required=True, help="libc.so")
    args = cli.parse_args()
    bad = 0
    with tempfile.TemporaryDirectory() as scratch:
        place = pathlib.Path(scratch)
        link = place / "interpreter"
        machine = struct.unpack_from("<H", args.velc.read_bytes()[:64], 18)[0]
        driver = place / "driver"
        subprocess.run([args.cc, "-O2", "-Wall", "-Wextra", "-Werror", "-fPIE", "-pie", HERE / "crafted.c",
                        f"-Wl,--dynamic-linker,{link}", "-o", driver], check=True)
        for name, argv, wanted, same in cases(Files(place, machine, link), driver, machine == 62):
            got = {}
            for which in ("musl", "velc"):
                link.unlink(missing_ok=True)
                link.symlink_to(getattr(args, which).resolve())
                # The libraries are found through the environment, so the files need no path.
                got[which] = result(["env", f"LD_LIBRARY_PATH={place}", *[link if a is None else a for a in argv]], 20)
            ok = got["velc"][0] == wanted and (not same or got["musl"][0] == wanted)
            bad += not ok
            print(f"{'ok  ' if ok else 'FAIL'} {name}: velc {got['velc'][0]}, musl {got['musl'][0]}")
            if not ok:
                print(f"     wanted {wanted}; velc said {got['velc'][1]!r}")
    if bad:
        print(f"{bad} files are not used as they should")
    else:
        print("PASS hand-made objects and programs")
    return bool(bad)


if __name__ == "__main__":
    sys.exit(main())
