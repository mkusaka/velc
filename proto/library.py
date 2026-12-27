#!/usr/bin/env python3
"""Put the crates in the place of the units that they replace, in libc.a and libc.so.

usage: library.py UNITS CRATES OUT CRT NAME...
UNITS has the objects of the shipped units NAME, CRATES those of build.py, CRT is the
directory with crt1.o. OUT gets present/ and proto/, each with crt1.o, libc.a and
libc.so. Both archives are cut in the same way, also on x86-64, where the shipped
archive is not cut yet.
"""
import pathlib
import shutil
import subprocess
import sys

HERE = pathlib.Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / "tools")]
import build
import split_unit

REPLACED = {"thread", "wait", "thread_sync_extra", "tsd", "cancel"}
PRIVATE = "{ local: _R*; _ZN*; };\n"


def cut(blobs):
    """[(member, bytes)], as archive() of tools/aarch64/sdk.py."""
    seen, keep, members = set(), set(), {}
    for blob in blobs.values():
        defined, optional = split_unit.inspect(blob)
        keep |= optional | (defined & seen)
        seen |= defined
    for unit, blob in blobs.items():
        for name, data in split_unit.split(unit, blob, keep).items():
            assert name not in members, name
            members[name] = data
    return members


def make(out, crt, blobs, linker, rename=None):
    shutil.rmtree(out, ignore_errors=True)
    parts = out / "members"
    parts.mkdir(parents=True)
    members = cut(blobs)
    for name, data in members.items():
        (parts / name).write_bytes(data)
    subprocess.run(["ar", "crsD", out / "libc.a", *(parts / n for n in members)], check=True)
    whole = out / "objects"
    whole.mkdir()
    for name, data in {**blobs, "ldso": linker}.items():
        (whole / f"{name}.o").write_bytes(data)
    (out / "map").write_text(PRIVATE)
    subprocess.run(["ld", "-shared", "-e", "_dlstart", f"--dynamic-list={HERE.parent}/crates/velc-ldso/src/dynamic.list",
                    f"--version-script={out}/map", "-soname", "libc.so", "-z", "defs", "-z", "now", "-z", "relro", "-z", "text",
                    "-z", "noexecstack", "--hash-style=both", "--build-id=sha1", "-o", out / "libc.so", *sorted(whole.glob("*.o"))], check=True)
    for name in ("crt1.o", "Scrt1.o"):
        if (crt / name).exists():
            shutil.copy(crt / name, out / name)
    print(out.name, len(blobs), "objects", len(members), "members")


def main():
    units, crates, out, crt = (pathlib.Path(p).resolve() for p in sys.argv[1:5])
    names = [n for n in sys.argv[5:] if n != "ldso"]
    old = {n: (units / f"{n}.o").read_bytes() for n in names}
    assert REPLACED <= old.keys()
    linker = (units / "ldso.o").read_bytes()
    make(out / "present", crt, old, linker)
    new = {n: b for n, b in old.items() if n not in REPLACED}
    new |= {c: (crates / f"{c}.o").read_bytes() for c in build.CRATES}
    make(out / "proto", crt, new, linker)


if __name__ == "__main__":
    main()
