#!/usr/bin/env python3
"""Compare calls of stdio between C libraries, by time and by the instructions of one call.

usage: run.py --work NEW --musl PREFIX [--host] [--rounds N] [--only TEXT...] NAME=LIB...

LIB is a directory with crt1.o and libc.a or libvelc.a. One object is linked statically with
musl, with every LIB and with --host against the glibc of this machine. Each is linked in three
layouts, with 0, 20 and 44 bytes before the first function, because the place of a loop in memory
changes its time. In a round every program runs once on one CPU, in an order that turns. A ratio
is that of a library to musl in the same round and layout; the median, the quartiles and the
extremes of these are shown. `musl2` is a second run of musl and shows the noise.

step.c gives the instructions of one call, the sixth, with the names of the functions that they
are in. It writes them to WORK/trace, with the text of each.
"""
import argparse
import collections
import json
import os
import pathlib
import platform
import re
import statistics
import subprocess

HERE = pathlib.Path(__file__).resolve().parent
PADS = (0, 20, 44)


def output(*command):
    return subprocess.run([str(c) for c in command], check=True, capture_output=True, text=True).stdout


def link(work, musl, libs, host):
    flags = ["-O2", "-fno-builtin", "-fno-pie", "-w"]
    output("gcc", *flags, "-nostdinc", "-isystem", musl / "include", "-c", "-o", work / "bench.o", HERE / "bench.c")
    if host:
        output("gcc", *flags, "-c", "-o", work / "host.o", HERE / "bench.c")
    output("gcc", "-O2", "-w", "-o", work / "step", HERE / "step.c")
    programs = {}
    for pad in PADS:
        (work / "pad.s").write_text(f".text\n.skip {pad}\n")
        output("gcc", "-c", "-o", work / f"pad{pad}.o", work / "pad.s")
        for name, lib in {"musl": musl / "lib", **libs}.items():
            archive = next(p for p in (lib / "libvelc.a", lib / "libc.a") if p.exists())
            ends = [[lib / "crti.o"], [lib / "crtn.o"]] if (lib / "crti.o").exists() else [[], []]
            programs[name, pad] = work / f"{name}-{pad}"
            output("gcc", "-static", "-no-pie", "-nostdlib", "-o", programs[name, pad], lib / "crt1.o", *ends[0], work / f"pad{pad}.o",
                   work / "bench.o", "-Wl,--start-group", archive, "-lgcc", "-lgcc_eh", "-Wl,--end-group", *ends[1])
        if host:
            programs["glibc", pad] = work / f"glibc-{pad}"
            output("gcc", "-static", "-no-pie", "-o", programs["glibc", pad], work / f"pad{pad}.o", work / "host.o")
        programs["musl2", pad] = programs["musl", pad]
    return programs


def traces(work, programs, cases, names):
    """The instructions of one call for each case, number of threads and library."""
    (work / "trace").mkdir()
    found = {}
    for name in names:
        program = programs[name, 0]
        mark = next(line.split()[0] for line in output("nm", program).splitlines() if line.endswith(" mark"))
        text, inside = {}, ""
        for line in output("objdump", "-d", "--no-show-raw-insn", program).splitlines():
            if m := re.match(r"[0-9a-f]+ <(.*)>:", line):
                inside = m[1]
            elif m := re.match(r"\s*([0-9a-f]+):\t(.*)", line):
                text[int(m[1], 16)] = (inside, re.sub(r"\s+", " ", m[2]))
        for case in cases:
            for threads in (1, 2):
                steps = output(work / "step", mark, program, case, threads, "trace").split("\n")[:-1]
                rows = [text.get(int(s.split()[0], 16), ("?", s)) + (s,) for s in steps]
                # What is not part of the library, and the end of an exclusive pair that was left.
                rows = [r for r in rows if not re.match(r"(mark|main|b_\w+)$", r[0])]
                found[case, threads, name] = collections.Counter(r[0] for r in rows)
                file = work / "trace" / f"{case.replace('/', '-').replace('%', '')}.{threads}.{name}"
                file.write_text("".join(f"{r[0]:32} {r[2]:>10} {r[1]}\n" for r in rows))
    return found


def main():
    cli = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    cli.add_argument("--work", type=pathlib.Path, required=True)
    cli.add_argument("--musl", type=pathlib.Path, required=True)
    cli.add_argument("--host", action="store_true")
    cli.add_argument("--rounds", type=int, default=12)
    cli.add_argument("--samples", type=int, default=3)
    cli.add_argument("--milliseconds", type=float, default=2, help="length of a sample under musl")
    cli.add_argument("--only", nargs="*", default=[])
    cli.add_argument("libs", nargs="+", metavar="NAME=LIB")
    args = cli.parse_args()
    args.work.mkdir(parents=True)
    libs = {n: pathlib.Path(p) for n, p in (x.split("=", 1) for x in args.libs)}
    programs = link(args.work, args.musl, libs, args.host)
    names = list(dict.fromkeys(n for n, _ in programs))
    cases = [c for c in output(programs["musl", 0]).split() if not args.only or any(o in c for o in args.only)]
    cpu = str(os.cpu_count() - 1)

    counted = traces(args.work, programs, cases, [n for n in names if n != "musl2"])
    print("instructions of one call")
    for case in cases:
        for threads in (1, 2):
            print(f"I {case:20} {threads} " + " ".join(f"{n}={sum(counted[case, threads, n].values())}" for n in names if n != "musl2"))
    for (case, threads, name), where in counted.items():
        print(f"W {case} {threads} {name}: " + " ".join(f"{k}={v}" for k, v in where.items()))

    def sample(program, case, threads, count, samples):
        out = output("taskset", "-c", cpu, program, case, threads, count, samples)
        return min(float(x) for x in out.split())

    raw = {}
    for case in cases:
        for threads in (1, 2):
            count = 1000
            while (took := sample(programs["musl", 0], case, threads, count, 1) * count / 1e6) < args.milliseconds / 4:
                count *= 4
            count = max(1, round(count * args.milliseconds / took))
            raw[case, threads] = {n: {p: [] for p in PADS} for n in names}
            for r in range(args.rounds):
                pad, k = PADS[r % len(PADS)], (r // len(PADS) + r) % len(names)
                for name in names[k:] + names[:k]:
                    raw[case, threads][name][pad].append(sample(programs[name, pad], case, threads, count, args.samples))
    info = pathlib.Path("/proc/cpuinfo").read_text().split("\n\n")[0]
    print("cpu", " ".join(re.findall(r"(?:model name|CPU implementer|CPU part)\s*:\s*(.*)", info)), platform.platform(), "load", os.getloadavg())
    print("T case threads library ns ratio-to-musl first-quartile third-quartile lowest highest")
    for (case, threads), by in raw.items():
        for name in names:
            times = [t for p in PADS for t in by[name][p]]
            ratios = [t / m for p in PADS for t, m in zip(by[name][p], by["musl"][p])]
            q = statistics.quantiles(ratios, n=4)
            print(f"T {case:20} {threads} {name:8} {statistics.median(times):8.2f} {statistics.median(ratios):6.3f}"
                  f" {q[0]:6.3f} {q[2]:6.3f} {min(ratios):6.3f} {max(ratios):6.3f}")
    (args.work / "result.json").write_text(json.dumps({"cpu": info, "raw": {f"{c} {t}": v for (c, t), v in raw.items()}}))


if __name__ == "__main__":
    main()
