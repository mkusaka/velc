import itertools
import json
import random
import statistics
import subprocess
import sys

cpu, output, rounds = sys.argv[1:]
rng = random.Random(48048)
widths = ["ffs", "ffsl", "ffsll"]
modes = ["zero", "signed-random", "odd", "low-tail", "high-tail"]
owners = ["old", "aa", "new", "musl", "glibc"]
cases = list(itertools.product(range(3), range(5)))
groups = {case: [] for case in cases}
with open(output, "x", encoding="utf-8") as f:
    for j in range(int(rounds)):
        rng.shuffle(cases)
        for lane, mode in cases:
            order = owners[:]
            rng.shuffle(order)
            row = {x: list(map(int, subprocess.check_output(
                ["taskset", "-c", cpu, "./" + x, str(lane), str(mode)],
                timeout=12).split())) for x in order}
            if any(len(v) != 4 for v in row.values()) or len({tuple(v[1:]) for v in row.values()}) != 1:
                raise RuntimeError(f"digest/observations mismatch: {lane}, {mode}: {row}")
            f.write(json.dumps([j,lane,mode,row])+"\n")
            f.flush()
            groups[lane,mode].append(row)
print("lane case old aa new musl glibc ns/call median [Q1,Q3]; paired A/A,new % median [Q1,Q3]")
def summary(data):
    a,b,c=statistics.quantiles(data,n=4,method="inclusive")
    return f"{b:.2f}[{a:.2f},{c:.2f}]"
for (lane,mode), rows in sorted(groups.items()):
    run=[summary([r[x][0]/r[x][-1] for r in rows]) for x in owners]
    paired=[summary([100*(r[x][0]/r["old"][0]-1) for r in rows]) for x in ("aa","new")]
    print(widths[lane],modes[mode],*run,"|",*paired)
