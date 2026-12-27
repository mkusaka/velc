#!/usr/bin/env python3
"""Put the crates in the place of the units that they replace, in libc.a and libc.so.

usage: library.py UNITS CRATES META OUT CRT NAME...
UNITS has the objects of the shipped units NAME, CRATES those of build.py, META the same
made with -Cmetadata, CRT is the directory with crt1.o. OUT gets a directory with crt1.o,
libc.a and libc.so for each way:
  present   the shipped units
  proto     the crates, all cut into one member for each function
  entries   the same, but only velc_entry is cut
  renamed   as proto; each mangled name _R... is __velc_R... in the archive
  meta      as proto, from the objects of META
All archives are cut in the same way, also on x86-64, where the shipped one is not cut yet.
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


def cut(blobs, whole=()):
    """[(member, bytes)], as archive() of tools/aarch64/sdk.py."""
    seen, keep, members = set(), set(), {}
    for blob in blobs.values():
        defined, optional = split_unit.inspect(blob)
        keep |= optional | (defined & seen)
        seen |= defined
    for unit, blob in blobs.items():
        for name, data in ({f"{unit}.o": blob} if unit in whole else split_unit.split(unit, blob, keep)).items():
            assert name not in members, name
            members[name] = data
    return members


def make(out, crt, blobs, linker, whole=()):
    shutil.rmtree(out, ignore_errors=True)
    parts = out / "members"
    parts.mkdir(parents=True)
    members = cut(blobs, whole)
    for name, data in members.items():
        (parts / name).write_bytes(data)
    subprocess.run(["ar", "crsD", out / "libc.a", *(parts / n for n in members)], check=True)
    objects = out / "objects"
    objects.mkdir()
    for name, data in {**blobs, "ldso": linker}.items():
        (objects / f"{name}.o").write_bytes(data)
    (out / "map").write_text(PRIVATE)
    subprocess.run(["ld", "-shared", "-e", "_dlstart", f"--dynamic-list={HERE.parent}/crates/velc-ldso/src/dynamic.list",
                    f"--version-script={out}/map", "-soname", "libc.so", "-z", "defs", "-z", "now", "-z", "relro", "-z", "text",
                    "-z", "noexecstack", "--hash-style=both", "--build-id=sha1", "-o", out / "libc.so", *sorted(objects.glob("*.o"))], check=True)
    for name in ("crt1.o", "Scrt1.o"):
        if (crt / name).exists():
            shutil.copy(crt / name, out / name)
    print(out.name, len(blobs), "objects", len(members), "members")


def main():
    units, crates, meta, out, crt = (pathlib.Path(p).resolve() for p in sys.argv[1:6])
    names = [n for n in sys.argv[6:] if n != "ldso"]
    old = {n: (units / f"{n}.o").read_bytes() for n in names}
    assert REPLACED <= old.keys()
    linker = (units / "ldso.o").read_bytes()
    make(out / "present", crt, old, linker)
    rest = {n: b for n, b in old.items() if n not in REPLACED}
    new = rest | {c: (crates / f"{c}.o").read_bytes() for c in build.CRATES}
    make(out / "proto", crt, new, linker)
    make(out / "entries", crt, new, linker, [c for c in build.CRATES if c != "velc_entry"])
    make(out / "meta", crt, rest | {c: (meta / f"{c}.o").read_bytes() for c in build.CRATES}, linker)
    emit = split_unit.emit
    split_unit.emit = lambda machine, flags, sections, symbols: emit(machine, flags, sections, {
        k: s._replace(name="__velc" + s.name) if s.name.startswith("_R") else s for k, s in symbols.items()})
    make(out / "renamed", crt, new, linker)


if __name__ == "__main__":
    main()
