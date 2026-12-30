#!/usr/bin/env python3
"""A Rust program may have a crate with the name of one of velc's, and a function of the same name in it.

usage: foreign.py LIB      LIB has crt1.o and libc.a (or libvelc.a)

rustc makes the mangled name from the name of the crate, the path and -Cmetadata. Without the
option, two crates of one name make the same names, and a linker takes the first one it finds or
refuses the second. velc's units have an option of their own. For each Rust function that velc's archive
defines for other members, a crate with this function is compiled: its name must be another
one, and a program that calls both must run. With velc's option the names must be equal, or this test tests nothing.
"""
import pathlib
import re
import subprocess
import sys
import tempfile

FLAGS = ["--edition=2024", "-Cpanic=abort", "-Copt-level=3", "-Crelocation-model=pic", "-Ccodegen-units=1", "--emit=obj"]
CRATE = """#![no_std]
#[inline(never)]
pub fn {name}(x: u32) -> u32 {{ core::hint::black_box(x) + 1 }}
#[unsafe(no_mangle)]
pub extern "C" fn {crate}_foreign(x: u32) -> u32 {{ {name}(x) }}
"""


def names(path):
    text = subprocess.run(["nm", "-g", "--defined-only", path], capture_output=True, text=True, check=True).stdout
    return {line.split()[2] for line in text.splitlines() if len(line.split()) == 3}


def simple(name):
    """(crate, function) of a function at the root of a crate."""
    if m := re.match(r"_RNvCs[0-9A-Za-z]+_([0-9]+)", name):
        crate, rest = name[m.end():m.end() + int(m[1])], name[m.end() + int(m[1]):]
        if (n := re.fullmatch(r"([0-9]+)([a-z]\w*)", rest)) and int(n[1]) == len(n[2]):
            return crate, n[2]
    return None


def main():
    lib = pathlib.Path(sys.argv[1])
    archive = next(p for p in (lib / "libc.a", lib / "libvelc.a") if p.exists())
    ours = names(archive)
    mangled = [n for n in ours if n.startswith(("_R", "_ZN"))]
    found = sorted((*pair, symbol) for symbol in mangled if (pair := simple(symbol)))
    bad = []
    with tempfile.TemporaryDirectory(prefix="velc-foreign-") as work:
        work = pathlib.Path(work)
        for crate, name, symbol in found:
            (work / "lib.rs").write_text(CRATE.format(crate=crate, name=name))
            made = {}
            for how, more in (("own", ["-Cmetadata=velc"]), ("foreign", [])):
                subprocess.run(["rustc", "--crate-name", crate, "--crate-type=lib", *FLAGS, *more, "-o", work / f"{how}.o", work / "lib.rs"], check=True)
                made[how] = names(work / f"{how}.o")
            if symbol not in made["own"]:
                bad.append(f"{crate}::{name}: the names differ even with the option of velc")
            if both := made["foreign"] & ours:
                bad.append(f"{crate}::{name}: a crate of a program has the name {sorted(both)} too")
            (work / "main.c").write_text(f"unsigned {crate}_foreign(unsigned); extern char f[] __asm__(\"{symbol}\"); char *volatile user = f;\n"
                                         f"int main(void) {{ return {crate}_foreign(41) != 42 || !user; }}\n")
            done = subprocess.run(["gcc", "-static", "-no-pie", "-nostdlib", "-fno-builtin", "-w", "-o", work / "main", lib / "crt1.o", work / "main.c",
                                   work / "foreign.o", "-Wl,--start-group", archive, "-lgcc", "-lgcc_eh", "-Wl,--end-group"], capture_output=True, text=True)
            if done.returncode or (code := subprocess.run([work / "main"]).returncode):
                bad.append(f"{crate}::{name}: " + (done.stderr[-300:] or f"exit {code}"))
    for line in bad:
        print("  ", line)
    print(f"{len(mangled)} Rust names between members, {len(found)} of them at the root of a crate and tried in a program: {len(bad)} wrong")
    return bool(bad)


if __name__ == "__main__":
    sys.exit(main())
