#!/usr/bin/env python3
"""Compare the speed of velc and musl on native AArch64 Linux.

One object is linked statically with musl, with a second copy of musl and with
velc, and optionally with a velc made before a change and with the host's
glibc. The iterations of each case are fixed once, from musl, and kept in the
result. Every round runs all programs in a rotated order on one CPU (cases with
threads use all CPUs). The value of a program is the median over the rounds of
its fastest sample.

The second copy of musl shows the noise: a case is

  undetermined  if the two copies differ by more than NOISE
  slower        if velc takes more than 1 + TOLERANCE times as long as musl and
                the difference is over three times that of the two copies
  faster        likewise in the other direction
  equal         otherwise

glibc is only a reference and takes no part in the verdict.
"""
import argparse
import json
import os
import pathlib
import platform
import statistics
import subprocess
import sys

HERE = pathlib.Path(__file__).resolve().parent
NOISE, TOLERANCE = 0.05, 0.05
THREADS = ("threads", "contended", "pingpong", "create-join", "process/")


def link(args, work):
    obj = work / "bench.o"
    subprocess.run(["gcc", "-O2", "-fno-builtin", "-nostdinc", "-isystem", args.musl / "include",
                    "-w", "-c", "-o", obj, HERE / "bench.c"], check=True)
    programs = {}
    for name, lib in (("musl", args.musl / "lib"), ("musl-again", args.musl / "lib"), ("velc", args.velc),
                      ("before", args.before)):
        if lib is None:
            continue
        ends = [[lib / "crti.o"], [lib / "crtn.o"]] if (lib / "crti.o").exists() else [[], []]
        programs[name] = work / name
        subprocess.run(["gcc", "-static", "-no-pie", "-nostdlib", "-o", work / name, lib / "crt1.o", *ends[0], obj,
                        "-Wl,--start-group", lib / "libc.a", "-lgcc", "-lgcc_eh", "-Wl,--end-group", *ends[1]], check=True)
    if args.glibc:
        programs["glibc"] = work / "glibc"
        subprocess.run(["gcc", "-O2", "-fno-builtin", "-w", "-static", "-o", work / "glibc", HERE / "bench.c", "-lm"], check=True)
    return programs


def sample(program, case, count, samples, cpu):
    pin = [] if any(t in case for t in THREADS) else ["taskset", "-c", str(cpu)]
    out = subprocess.run([*pin, program, case, str(count), str(samples)], check=True, capture_output=True, text=True, timeout=300)
    return [float(x) for x in out.stdout.split()]


def main():
    cli = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    cli.add_argument("--musl", type=pathlib.Path, required=True, help="musl install prefix")
    cli.add_argument("--velc", type=pathlib.Path, required=True, help="lib directory made by sdk.py")
    cli.add_argument("--before", type=pathlib.Path, help="lib directory of an earlier velc")
    cli.add_argument("--glibc", action="store_true", help="also link with the host's static glibc")
    cli.add_argument("--work", type=pathlib.Path, required=True)
    cli.add_argument("--rounds", type=int, default=7)
    cli.add_argument("--samples", type=int, default=3)
    cli.add_argument("--milliseconds", type=float, default=2, help="length of a sample under musl")
    cli.add_argument("--cpu", type=int, default=os.cpu_count() - 1)
    cli.add_argument("only", nargs="*", help="substrings of case names")
    args = cli.parse_args()
    args.work.mkdir(parents=True, exist_ok=True)
    programs = link(args, args.work)
    names = subprocess.run([programs["musl"]], check=True, capture_output=True, text=True).stdout.split()
    names = [n for n in names if not args.only or any(o in n for o in args.only)]
    counts = {}
    for case in names:
        count = 1
        while True:
            took = min(sample(programs["musl"], case, count, 1, args.cpu)) * count / 1e6
            if took >= args.milliseconds / 4 or count >= 1 << 28:
                break
            count *= 4
        counts[case] = max(1, round(count * args.milliseconds / max(took, 1e-3)))
    values = {case: {p: [] for p in programs} for case in names}
    order = list(programs)
    for r in range(args.rounds):
        for i, case in enumerate(names):
            k = (r + i) % len(order)
            for p in order[k:] + order[:k]:
                values[case][p].append(min(sample(programs[p], case, counts[case], args.samples, args.cpu)))
    rows, verdicts = {}, {}
    for case in names:
        mid = {p: statistics.median(v) for p, v in values[case].items()}
        base = min(mid["musl"], mid["musl-again"])
        noise = abs(mid["musl"] - mid["musl-again"]) / base
        change = mid["velc"] / statistics.mean((mid["musl"], mid["musl-again"])) - 1
        if noise > NOISE:
            verdict = "undetermined"
        elif abs(change) > TOLERANCE and abs(change) > 3 * noise:
            verdict = "slower" if change > 0 else "faster"
        else:
            verdict = "equal"
        verdicts[verdict] = verdicts.get(verdict, 0) + 1
        rows[case] = {"verdict": verdict, "ratio": round(change + 1, 3), "noise": round(noise, 3),
                      "count": counts[case], "median": mid, "rounds": values[case]}
        print(f"{verdict:12} {case:24} {change + 1:7.2f}  " + "  ".join(f"{p} {v:.1f}" for p, v in mid.items()))
    print(json.dumps(verdicts))
    cpu = pathlib.Path("/proc/cpuinfo").read_text().split("\n\n")[0]
    (args.work / "result.json").write_text(json.dumps({
        "kernel": platform.platform(), "cpus": os.cpu_count(), "cpuinfo": cpu, "load": os.getloadavg(),
        "arguments": {k: str(v) for k, v in vars(args).items()}, "noise": NOISE, "tolerance": TOLERANCE,
        "verdicts": verdicts, "cases": rows}, indent=1) + "\n")


if __name__ == "__main__":
    sys.exit(main())
