#!/usr/bin/env python3
"""Small programs with each C library: size, instructions, and other Rust code beside it.

usage: programs.py WORK MUSL_PREFIX LIB...    LIB has libc.a and crt1.o
"""
import os
import pathlib
import shutil
import subprocess
import sys

HERE = pathlib.Path(__file__).resolve().parent / "programs"
work, musl, libs = pathlib.Path(sys.argv[1]).resolve(), pathlib.Path(sys.argv[2]), [pathlib.Path(p) for p in sys.argv[3:]]
work.mkdir(parents=True, exist_ok=True)
sides = {"musl": musl / "lib"} | {p.name: p for p in libs}
bad = 0


def run(*line, **more):
    return subprocess.run([str(x) for x in line], text=True, capture_output=True, **more)


def compile(name):
    done = run("gcc", "-O2", "-fno-builtin", "-fno-pie", "-nostdinc", "-isystem", musl / "include", "-isystem", "/usr/include",
               "-isystem", f"/usr/include/{os.uname().machine}-linux-gnu", "-w", "-c", "-o", work / f"{name}.o", HERE / f"{name}.c")
    if done.returncode:
        sys.exit(done.stderr)


def link(name, side, *more, out=None):
    lib = sides[side]
    ends = ([lib / "crti.o"], [lib / "crtn.o"]) if (lib / "crti.o").exists() else ([], [])
    exe = work / (out or f"{name}-{side}")
    done = run("gcc", "-static", "-no-pie", "-nostdlib", "-o", exe, lib / "crt1.o", *ends[0], work / f"{name}.o", *more,
               "-Wl,--start-group", lib / "libc.a", "-lgcc", "-lgcc_eh", "-Wl,--end-group", *ends[1])
    return exe, done


print("== size: text + data (bytes in memory), stripped file")
for name in ("empty", "mutex", "thread", "three"):
    compile(name)
    row = []
    for side in sides:
        exe, done = link(name, side)
        if done.returncode:
            sys.exit(done.stderr)
        code = run("timeout", "20", exe).returncode
        bad += code != 0
        text, data, bss = map(int, run("size", exe).stdout.splitlines()[1].split()[:3])
        shutil.copy(exe, work / "stripped")
        run("strip", work / "stripped")
        row.append(f"{side} {text}+{data} bss {bss} file {(work / 'stripped').stat().st_size} exit {code}")
    print(f"{name:7}", " | ".join(row))
print("== libc.a, libc.so")
for side, lib in sides.items():
    sizes = [line.split()[:2] for line in run("size", lib / "libc.a").stdout.splitlines()[1:]]
    print(side, "archive", (lib / "libc.a").stat().st_size, "members", len(sizes), "text", sum(int(a) for a, _ in sizes), "data", sum(int(b) for _, b in sizes),
          "| libc.so", run("size", lib / "libc.so").stdout.splitlines()[1].split()[:3] if (lib / "libc.so").exists() else "-")
print("== instructions of the processor in user mode")
compile("count")
rows = {}
for side in [s for s in ("musl", "present", "proto", "inline") if s in sides]:
    exe, done = link("count", side)
    if done.returncode:
        sys.exit(done.stderr)
    got = run(exe)
    if got.returncode:
        print("no counter:", got.stderr.strip())
        break
    for line in got.stdout.splitlines():
        case, value = line.split("\t")
        rows.setdefault(case, {})[side] = value
for case, row in rows.items():
    print(f"{case:24}", row)

print("== another crate with the name velc_mutex and a function mutex_lock")
flags = ["-Cpanic=abort", "-Copt-level=3", "-Ccodegen-units=1", "--edition=2024"]
for what, more in (("without -Cmetadata", []), ("with -Cmetadata", ["-Cmetadata=other"])):
    for line in (["--crate-name", "velc_mutex", "--crate-type=lib", *more, "-o", work / "libvelc_mutex.rlib", HERE / "foreign_lib.rs"],
                 ["--crate-name", "foreign", "--crate-type=staticlib", "--extern", f"velc_mutex={work / 'libvelc_mutex.rlib'}", "-o", work / "foreign.a", HERE / "foreign.rs"]):
        done = run("rustc", *flags, *line)
        if done.returncode:
            sys.exit(done.stderr)
    compile("foreign")
    names = [line.split()[-1] for line in run("nm", "-g", "--defined-only", work / "foreign.a").stdout.splitlines() if "mutex_lock" in line]
    print(what, names)
    for side in ("musl", "present", "proto", "renamed", "meta"):
        for order in ("before", "after"):
            lib = sides[side]
            parts = [work / "foreign.a", lib / "libc.a"] if order == "before" else [lib / "libc.a", work / "foreign.a", lib / "libc.a"]
            ends = ([lib / "crti.o"], [lib / "crtn.o"]) if (lib / "crti.o").exists() else ([], [])
            exe = work / "foreign"
            exe.unlink(missing_ok=True)
            done = run("gcc", "-static", "-no-pie", "-nostdlib", "-o", exe, lib / "crt1.o", *ends[0], work / "foreign.o", *parts, "-lgcc", "-lgcc_eh", lib / "libc.a", *ends[1])
            text = done.stderr.strip().splitlines()
            print("  ", side, "foreign", order, "libc:", f"exit {run('timeout', '20', exe).returncode}" if done.returncode == 0 else "no link: " + (text[0] if text else "")[-160:])
print("== a Rust program with std")
target = f"{os.uname().machine}-unknown-linux-musl"
if run("rustup", "target", "add", target).returncode:
    print("no std for", target)
else:
    # The unwinder that Rust brings for musl; the one of this gcc needs glibc.
    root = pathlib.Path(run("rustc", "--print", "sysroot").stdout.strip()) / "lib/rustlib" / target / "lib/self-contained"
    unwind = root / "libunwind.a"
    print("   from Rust:", *(p.name for p in root.glob("*")))
    for side, lib in sides.items():
        ends = ([lib / "crti.o"], [lib / "crtn.o"]) if (lib / "crti.o").exists() else ([], [])
        script = work / "cc"
        # The linker of rustc gets the objects, and our C library in the place of its own.
        script.write_text("#!/usr/bin/env python3\nimport subprocess, sys\n"
                          "args = [a for a in sys.argv[1:] if a not in ('-lc', '-lgcc_eh', '-lgcc', '-static-pie', '-lunwind')]\n"
                          f"line = ['gcc', '-static', '-no-pie', '-nostdlib', {str(lib / 'crt1.o')!r}, *{[str(e) for e in ends[0]]!r}, *args, '-Wl,--start-group', {str(lib / 'libc.a')!r}, '-lgcc', {str(unwind)!r}, '-Wl,--end-group', *{[str(e) for e in ends[1]]!r}]\n"
                          "sys.exit(subprocess.run(line).returncode)\n")
        script.chmod(0o755)
        exe = work / f"std-{side}"
        done = run("rustc", f"--target={target}", "--edition=2024", "-Copt-level=2", "-Crelocation-model=static", "-Clink-self-contained=no", "-Ctarget-feature=+crt-static",
                   f"-Clinker={script}", "-o", exe, HERE / "std.rs")
        if done.returncode:
            print("  ", side, "no link:", [line for line in done.stderr.splitlines() if "undefined" in line or "multiple" in line][:6])
        else:
            got = run("timeout", "20", exe)
            print("  ", side, "exit", got.returncode, got.stdout.strip(), got.stderr[-200:])
print("bad:", bad)
sys.exit(bool(bad))
