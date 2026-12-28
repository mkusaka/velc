#!/usr/bin/env python3
"""Compare program start and termination with musl.

exit.c is compiled once per variant against the musl headers. Static programs
and static PIEs are linked with each library; the dynamic program is one file
that runs under both interpreters. Output, status and what stays unread on a
shared standard input must be equal.

abort.c lets abort race with sigaction and _Fork in other threads.

secure.c runs setgid to one of the caller's other groups, with each subset of
the standard descriptors closed. Without such a group those runs are reported
as not run. The remaining link options only have to give a program that starts.
"""
import argparse
import json
import os
import pathlib
import platform
import shutil
import subprocess
import tempfile

HERE = pathlib.Path(__file__).resolve().parent
ENDINGS = ("return nested recursive leave quick underscore Exit abort concurrent waiting thread pthread_exit many print "
           "signal filtered closed stdin aux").split()


def cc(*argv):
    done = subprocess.run([str(a) for a in argv], capture_output=True, text=True)
    if done.returncode:
        raise SystemExit(done.stderr[-2000:])


def archive(lib):
    return next(p for p in (lib / "libc.a", lib / "libvelc.a") if p.exists())


def build(work, musl, velc):
    """{(kind, side): command prefix}"""
    out = {}
    base = ["gcc", "-O1", "-w", "-fno-builtin", "-nostdinc", "-isystem", musl / "include"]
    for variant, flags in (("", []), (" own _init", ["-DOWN_INIT"])):
        tag = "init" if variant else "plain"
        cc(*base, "-fPIC", *flags, "-c", HERE / "exit.c", "-o", work / f"{tag}.o")
        for side, lib in (("musl", musl / "lib"), ("velc", velc)):
            # musl's crti.o and crtn.o define _init and _fini themselves.
            ends = ([lib / "crti.o"], [lib / "crtn.o"]) if side == "musl" and not variant else ([], [])
            group = ["-Wl,--start-group", archive(lib), "-lgcc", "-lgcc_eh", "-Wl,--end-group"]
            for kind, start, mode in (("static", "crt1.o", ["-static", "-no-pie"]),
                                      ("static-pie", "rcrt1.o", ["-static-pie", "-Wl,-z,text"])):
                exe = work / f"{kind}-{tag}-{side}" / "exit"
                exe.parent.mkdir()
                cc("gcc", *mode, "-nostdlib", "-o", exe, lib / start, *ends[0], work / f"{tag}.o", *group, *ends[1])
                out[kind + variant, side] = [exe]
    lib = musl / "lib"
    cc("gcc", "-pie", "-nostdlib", "-o", work / "exit", lib / "Scrt1.o", lib / "crti.o", work / "plain.o",
       lib / "libc.so", "-lgcc", lib / "crtn.o")
    out["dynamic", "musl"], out["dynamic", "velc"] = [lib / "libc.so", work / "exit"], [velc / "libc.so", work / "exit"]
    return out


LAYOUTS = {
    "static": ["", "-z,execstack", "-z,norelro", "-z,noseparate-code", "-z,separate-code", "-z,max-page-size=4096"],
    "static-pie": ["", "-z,execstack", "-z,norelro", "-z,now", "-z,lazy", "-z,separate-code", "-z,pack-relative-relocs",
                   "-z,pack-relative-relocs,-z,norelro", "-z,max-page-size=4096", "-Bsymbolic", "-z,force-bti",
                   "--hash-style=sysv", "--hash-style=both", "--gc-sections", "-s"],
}


def linker(option):
    lld = option.startswith("LLD")
    option = option.removeprefix("LLD")
    return ["-fuse-ld=lld"] * lld + ([f"-Wl,{option}"] if option else [])


# Two writable segments, and headers in a segment that is not executable.
if shutil.which("ld.lld"):
    LAYOUTS = {k: v + ["LLD" + o for o in ("", "-z,norelro", "--pack-dyn-relocs=relr", "-z,separate-loadable-segments", "-O2,--icf=all,-s", "--no-rosegment")]
               for k, v in LAYOUTS.items()}


def layouts(work, musl, velc):
    """Programs that differ only in linker options."""
    rows = {}
    for side, lib in (("musl", musl / "lib"), ("velc", velc)):
        for kind, options in LAYOUTS.items():
            start, mode = ("crt1.o", ["-static", "-no-pie"]) if kind == "static" else ("rcrt1.o", ["-static-pie"])
            for option in options:
                ends = ([lib / "crti.o"], [lib / "crtn.o"]) if side == "musl" else ([], [])
                exe = work / "layout"
                cc("gcc", *mode, *linker(option), "-nostdlib", "-o", exe, lib / start, *ends[0],
                   work / "plain.o", "-Wl,--start-group", archive(lib), "-lgcc", "-lgcc_eh", "-Wl,--end-group", *ends[1])
                rows.setdefault(f"layout {kind} {option or 'default'}", {})[side] = run([exe], "print", work)
    return rows


def aborts(work, musl, velc):
    cc("gcc", "-O1", "-w", "-fno-builtin", "-nostdinc", "-isystem", musl / "include", "-fPIC", "-c",
       HERE / "abort.c", "-o", work / "abort.o")
    row = {}
    for side, lib in (("musl", musl / "lib"), ("velc", velc)):
        exe = work / f"abort-{side}"
        cc("gcc", "-static", "-no-pie", "-nostdlib", "-o", exe, lib / "crt1.o", work / "abort.o",
           "-Wl,--start-group", archive(lib), "-lgcc", "-lgcc_eh", "-Wl,--end-group")
        row[side] = run([exe], "", work, 90)
    return {"abort races": row}


def other_group():
    own = os.getegid()
    return next((g for g in os.getgroups() if g != own), None)


def secure(work, musl, velc):
    group = other_group()
    if group is None:
        return {}
    cc("gcc", "-O1", "-w", "-fno-builtin", "-nostdinc", "-isystem", musl / "include", "-fPIC", "-c",
       HERE / "secure.c", "-o", work / "secure.o")
    zone = work / "zone"
    zone.write_bytes(pathlib.Path("/usr/share/zoneinfo/Asia/Tokyo").read_bytes())
    os.chmod(work, 0o755)
    env = {"PLAIN": "value", "NLSPATH": str(work / "%N"), "MUSL_LOCPATH": str(work)}
    rows = {}
    for side, lib in (("musl", musl / "lib"), ("velc", velc)):
        ends = ([lib / "crti.o"], [lib / "crtn.o"]) if side == "musl" else ([], [])
        group_of = ["-Wl,--start-group", archive(lib), "-lgcc", "-lgcc_eh", "-Wl,--end-group"]
        for kind, start, mode, libs in (
                ("static", "crt1.o", ["-static", "-no-pie"], group_of),
                ("static-pie", "rcrt1.o", ["-static-pie"], group_of),
                ("dynamic", "Scrt1.o", ["-pie", f"-Wl,--dynamic-linker={lib / 'libc.so'}"], [lib / "libc.so", "-lgcc"])):
            exe = work / f"secure-{kind}-{side}"
            cc("gcc", *mode, "-nostdlib", "-o", exe, lib / start, *ends[0], work / "secure.o", *libs, *ends[1])
            os.chown(exe, -1, group)
            for privileged in (False, True):
                os.chmod(exe, 0o2755 if privileged else 0o755)
                for closed in range(8):
                    report = work / "report"
                    streams = " ".join(("<&-" if fd == 0 else f"{fd}>&-") if closed >> fd & 1 else
                                       ("</dev/null" if fd == 0 else f"{fd}>/dev/full") for fd in range(3))
                    done = subprocess.run(["sh", "-c", f'exec "$0" "$1" 9>"$2" {streams}', exe, zone, report], env=env, cwd=work)
                    text = report.read_text(errors="backslashreplace")
                    name = f"{'secure' if privileged else 'ordinary'} {kind} closed {closed}"
                    rows.setdefault(name, {})[side] = [done.returncode, text]
    if not any(" ids 1" in r["musl"][1] for r in rows.values()):
        raise SystemExit("the file system ignores setgid; use another TMPDIR")
    return rows


def run(command, ending, work, limit=5):
    with open(work / "input") as source:
        try:
            done = subprocess.run([*map(str, command), ending], stdin=source, capture_output=True, timeout=limit, env={"X": "y"})
            code, text = done.returncode, done.stdout + done.stderr
        except subprocess.TimeoutExpired as error:
            code, text = "timeout", (error.stdout or b"")
        text = text.decode(errors="backslashreplace").replace(str(pathlib.Path(command[-1]).parent), "DIR")
        return [code, text, os.lseek(source.fileno(), 0, os.SEEK_CUR)]


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--musl", type=pathlib.Path, required=True, help="musl install prefix")
    p.add_argument("--velc", type=pathlib.Path, required=True, help="directory with libc.a or libvelc.a, and crt1.o")
    p.add_argument("--out", type=pathlib.Path)
    a = p.parse_args()
    a.musl, a.velc = a.musl.resolve(), a.velc.resolve()  # The programs run in another directory.
    if platform.machine() not in ("aarch64", "x86_64"):
        raise SystemExit("native aarch64 or x86_64 required")
    rows, bad = {}, 0
    with tempfile.TemporaryDirectory(prefix="velc-exit-") as work:
        work = pathlib.Path(work)
        (work / "input").write_text("abc\ndef\n")
        programs = build(work, a.musl, a.velc)
        for kind in sorted({k for k, _ in programs}):
            for ending in ENDINGS:
                left, right = (run(programs[kind, side], ending, work) for side in ("musl", "velc"))
                rows[f"{kind} {ending}"] = {"musl": left, "velc": right}
        rows.update(layouts(work, a.musl, a.velc))
        rows.update(aborts(work, a.musl, a.velc))
        rows.update(secure(work, a.musl, a.velc))
    if not any(name.startswith("secure") for name in rows):
        print("not run: secure programs (no supplementary group)")
    for name, sides in rows.items():
        if sides["musl"] != sides["velc"]:
            bad += 1
            print(f"{name}\n    musl {sides['musl']}\n    velc {sides['velc']}")
    print(f"{len(rows) - bad}/{len(rows)} runs same")
    if a.out:
        a.out.write_text(json.dumps(rows, indent=1) + "\n")
    return bool(bad)


if __name__ == "__main__":
    raise SystemExit(main())
