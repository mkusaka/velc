#!/usr/bin/env python3
"""Compare calls of stdio between C libraries, by time and by the instructions of one call.

usage: run.py --work NEW --musl PREFIX [--host | --paired] [--rounds N] NAME=LIB... [--only TEXT...]

LIB is a directory with crt1.o and libc.a or libvelc.a. One object is linked statically with
musl, with every LIB and with --host against the glibc of this machine. Each is linked in three
layouts, with 0, 20 and 44 bytes before the first function, because the place of a loop in memory
changes its time. In a round every program runs once on one CPU, in an order that turns. A ratio
is that of a library to musl in the same round and layout; the median, the quartiles and the
extremes of these are shown. `musl2` is a second run of musl and shows the noise.

step.c gives the instructions of one call, the sixth, with the names of the functions that they
are in. It writes them to WORK/trace, with the text of each. With --paired, use prior=LIB and candidate=LIB, skip
instruction tracing, and compare by layout with an identical prior A/A.
--source may select a different paired driver using the same case-list
and timing command line as bench.c. --strict-prior requires both prior
limits to hold. A named --rare-case may lose to prior if it still
matches or beats musl in that layout.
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


def link(work, musl, libs, host, pads, paired, source):
    flags = ["-O2", "-fno-builtin", "-fno-pie", "-w"]
    output("gcc", *flags, "-nostdinc", "-isystem", musl / "include", "-c", "-o", work / "bench.o", source)
    if host:
        output("gcc", *flags, "-c", "-o", work / "host.o", HERE / "bench.c")
    programs = {}
    for pad in pads:
        alternate = ["-Wl,--sort-section=name,-Ttext=0x402020"] if paired and pad else []
        (work / "pad.s").write_text(f".text\n.skip {pad}\n")
        output("gcc", "-c", "-o", work / f"pad{pad}.o", work / "pad.s")
        for name, lib in {"musl": musl / "lib", **libs}.items():
            archive = next(p for p in (lib / "libvelc.a", lib / "libc.a") if p.exists())
            ends = [[lib / "crti.o"], [lib / "crtn.o"]] if (lib / "crti.o").exists() else [[], []]
            programs[name, pad] = work / f"{name}-{pad}"
            output("gcc", "-static", "-no-pie", "-nostdlib", *alternate, "-o", programs[name, pad], lib / "crt1.o", *ends[0], work / f"pad{pad}.o",
                   work / "bench.o", "-Wl,--start-group", archive, "-lgcc", "-lgcc_eh", "-Wl,--end-group", *ends[1])
        if host:
            programs["glibc", pad] = work / f"glibc-{pad}"
            output("gcc", "-static", "-no-pie", "-o", programs["glibc", pad], work / f"pad{pad}.o", work / "host.o")
        if paired:
            programs["aa", pad] = programs["prior", pad]
        else:
            programs["musl2", pad] = programs["musl", pad]
    return programs


def traces(work, programs, cases, names):
    """The instructions of one call for each case, number of threads and library."""
    output("gcc", "-O2", "-w", "-o", work / "step", HERE / "step.c")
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
    cli.add_argument("--paired", action="store_true", help="gate candidate against prior in each layout")
    cli.add_argument("--source", type=pathlib.Path, help="alternate C timing driver for --paired")
    cli.add_argument("--strict-prior", action="store_true", help="require both prior limits")
    cli.add_argument("--rare-case", action="append", default=[], metavar="CASE",
                     help="allow a prior loss only at or below musl time")
    cli.add_argument("--rounds", type=int, default=12)
    cli.add_argument("--samples", type=int, default=3)
    cli.add_argument("--milliseconds", type=float, default=2, help="length of a sample under musl")
    cli.add_argument("--only", nargs="*", default=[])
    cli.add_argument("libs", nargs="+", metavar="NAME=LIB")
    args = cli.parse_args()
    libs = {n: pathlib.Path(p) for n, p in (x.split("=", 1) for x in args.libs)}
    if args.paired and (args.host or set(libs) != {"prior", "candidate"} or args.rounds < 8 or args.rounds % 2):
        cli.error("--paired needs prior=LIB and candidate=LIB, an even number of rounds (at least eight), and no --host")
    if (args.source or args.strict_prior or args.rare_case) and not args.paired:
        cli.error("an alternate driver or timing gate requires --paired")
    args.work.mkdir(parents=True)
    pads = (0, 20) if args.paired else PADS
    programs = link(args.work, args.musl, libs, args.host, pads, args.paired, args.source or HERE / "bench.c")
    names = list(dict.fromkeys(n for n, _ in programs))
    cases = [c for c in output(programs["musl", 0]).split() if not args.only or any(o in c for o in args.only)]
    if not cases:
        cli.error("no cases selected")
    if set(args.rare_case) - set(cases):
        cli.error("every --rare-case must be selected")
    cpu = str(max(os.sched_getaffinity(0)))

    if not args.paired:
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
            raw[case, threads] = {n: {p: [] for p in pads} for n in names}
            for r in range(args.rounds):
                pad, k = pads[r % len(pads)], (r // len(pads) + r) % len(names)
                for name in names[k:] + names[:k]:
                    raw[case, threads][name][pad].append(sample(programs[name, pad], case, threads, count, args.samples))
    info = pathlib.Path("/proc/cpuinfo").read_text().split("\n\n")[0]
    print("cpu", " ".join(re.findall(r"(?:model name|CPU implementer|CPU part)\s*:\s*(.*)", info)), platform.platform(), "load", os.getloadavg())
    (args.work / "result.json").write_text(json.dumps({"cpu": info, "raw": {f"{c} {t}": v for (c, t), v in raw.items()}}))
    if args.paired:
        failed = False
        print("P case threads layout prior-ns candidate-ns musl-ns ratio ratio-q1 ratio-q3 delta-ns aa-q1 aa-q3 candidate/musl class gate")
        for (case, threads), by in raw.items():
            for pad in pads:
                a, b, m, aa = (by[n][pad] for n in ("prior", "candidate", "musl", "aa"))
                assert len(a) == len(b) == len(m) == len(aa) == args.rounds // 2
                ratios = [y / x for x, y in zip(a, b)]
                q1, _, q3 = statistics.quantiles(ratios)
                a1, _, a3 = statistics.quantiles([y / x for x, y in zip(a, aa)])
                ratio = statistics.median(ratios)
                delta = statistics.median(y - x for x, y in zip(a, b))
                loss = (ratio > 1.05 or delta > 1) if args.strict_prior else (ratio > 1.05 and delta > 1)
                reference = statistics.median(y / x for x, y in zip(m, b))
                rare = case in args.rare_case
                loss = loss and (not rare or reference > 1)
                failed |= loss
                layout = "alternate" if pad else "default"
                print(f"P {case} {threads} {layout} {statistics.median(a):.3f} {statistics.median(b):.3f} "
                      f"{statistics.median(m):.3f} {ratio:.4f} {q1:.4f} {q3:.4f} {delta:+.3f} "
                      f"{a1:.4f} {a3:.4f} {reference:.4f} {'rare' if rare else 'frequent'} {'FAIL' if loss else 'pass'}")
        return failed
    print("T case threads library ns ratio-to-musl first-quartile third-quartile lowest highest")
    for (case, threads), by in raw.items():
        for name in names:
            times = [t for p in PADS for t in by[name][p]]
            ratios = [t / m for p in PADS for t, m in zip(by[name][p], by["musl"][p])]
            q = statistics.quantiles(ratios, n=4)
            print(f"T {case:20} {threads} {name:8} {statistics.median(times):8.2f} {statistics.median(ratios):6.3f}"
                  f" {q[0]:6.3f} {q[2]:6.3f} {min(ratios):6.3f} {max(ratios):6.3f}")


if __name__ == "__main__":
    raise SystemExit(main())
