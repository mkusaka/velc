#!/usr/bin/env python3
"""Which entries of the dynamic table velc_boot takes, tag by tag.

usage: tags.py --musl PREFIX --velc LIB

One entry of a static PIE that changes nothing, DT_FLAGS_1, becomes each other
entry. An entry that velc takes must leave the program as it is, with musl too.
velc refuses the others before any constructor, with status 127 and no output.
musl reads none of them; that it takes them too is no part of this test.
"""
import argparse
import os
import pathlib
import struct
import subprocess
import tempfile

HERE = pathlib.Path(__file__).resolve().parent
FLAGS, FLAGS_1 = 30, 0x6FFFFFFB
# PLTGOT, HASH, STRTAB, SYMTAB, STRSZ, SYMENT, INIT, FINI, SONAME, SYMBOLIC, DEBUG, BIND_NOW, the
# arrays of functions with their sizes, PREINIT_ARRAY with its size, GNU_HASH, FLAGS_1, and what
# the two processors say about a PLT.
TAKEN = {3, 4, 5, 6, 10, 11, 12, 13, 16, 21, 24, 25, 26, 27, 28, 32, 33, 0x6FFFFEF5, FLAGS_1, 0x70000001, 0x70000003, 0x70000005}
# RELA, RELASZ, RELAENT and RELACOUNT are taken once, and the program has them. Zero ends the table.
END = 0


def entries():
    """(tag, value, whether velc takes it)"""
    near = {t + d for t in TAKEN for d in (-1, 0, 1)}
    for tag in sorted({*range(70), *near} - {END, FLAGS}):
        for value in (0, 4):
            yield tag, value, tag in TAKEN
    # DT_FLAGS may have everything except DF_TEXTREL.
    for value in range(32):
        yield FLAGS, value, not value & 4


def place(data):
    """Where the entry DT_FLAGS_1 is in the file."""
    start, = struct.unpack_from("<Q", data, 32)
    size, count = struct.unpack_from("<HH", data, 54)
    heads = [struct.unpack_from("<IIQQQQQQ", data, start + size * i) for i in range(count)]
    table, = [h for h in heads if h[0] == 2]
    found = [at for at in range(table[2], table[2] + table[5], 16) if struct.unpack_from("<Q", data, at)[0] == FLAGS_1]
    if len(found) != 1:
        raise SystemExit("the program has no single DT_FLAGS_1")
    return found[0]


def main():
    cli = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    cli.add_argument("--musl", type=pathlib.Path, required=True, help="musl install prefix")
    cli.add_argument("--velc", type=pathlib.Path, required=True, help="lib directory made by sdk.py, or target/velc")
    args = cli.parse_args()
    good = (39, b"static PIE\ndtor\n", b"")
    bad = counts = 0
    with tempfile.TemporaryDirectory(prefix="velc-tags-") as work:
        work = pathlib.Path(work)
        subprocess.run(["gcc", "-std=c11", "-O2", "-ffreestanding", "-fno-builtin", "-fPIE", "-DANY_LAYOUT", "-nostdinc",
                        "-isystem", args.musl / "include", "-c", HERE / "smoke.c", "-o", work / "app.o"], check=True)
        images = {}
        for side, lib in (("musl", args.musl / "lib"), ("velc", args.velc)):
            libc = next(p for p in (lib / "libc.a", lib / "libvelc.a") if p.exists())
            subprocess.run(["ld", "-static", "-pie", "--no-dynamic-linker", "-z", "now", "-z", "text", "-z", "noexecstack",
                            "-o", work / side, lib / "rcrt1.o", work / "app.o", "--start-group", libc,
                            *subprocess.run(["gcc", "-print-libgcc-file-name"], check=True, text=True, capture_output=True).stdout.split(),
                            "--end-group"], check=True)
            images[side] = (work / side).read_bytes()

        def start(side, entry):
            data = bytearray(images[side])
            if entry:
                struct.pack_into("<QQ", data, place(data), *entry)
            program = work / "variant"
            program.unlink(missing_ok=True)
            program.write_bytes(data)
            os.chmod(program, 0o700)
            run = subprocess.run([program, "normal"], capture_output=True, timeout=10, env={"PIE_PROBE": "1"})
            return run.returncode, run.stdout, run.stderr

        for side in images:
            if start(side, None) != good:
                raise SystemExit(f"{side}: the unchanged program fails: {start(side, None)}")
        for tag, value, taken in entries():
            for side in ("velc", "musl") if taken else ("velc",):
                got, want = start(side, (tag, value)), good if taken else (127, b"", b"")
                counts += 1
                if got != want:
                    bad += 1
                    print(f"{side}: entry {tag:#x} with {value}: {got} instead of {want}")
    print(f"static PIE entries: {counts - bad}/{counts} as expected")
    return bool(bad)


if __name__ == "__main__":
    raise SystemExit(main())
