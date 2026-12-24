"""Interleaved TSC samples for the same bench object. Inputs: prior and candidate static binaries."""
import os
import subprocess
import sys
from statistics import median

prior, candidate = map(os.path.abspath, sys.argv[1:3])
allowed = os.sched_getaffinity(0)
os.sched_setaffinity(0, {min(allowed)})
names = ("small strtold", "short exponent", "short fraction", "long compact", "small wcstold")
aa, old, new = [[] for _ in names], [[] for _ in names], [[] for _ in names]

def one(path):
    data = subprocess.check_output([path, "16000"], env={"LC_ALL": "C"}, text=True)
    rows = [list(map(int, line.split())) for line in data.splitlines()]
    assert [v[0] for v in rows] == list(range(len(names)))
    return [v[1] / v[2] for v in rows]

for _ in range(3):
    one(prior)
    one(candidate)
for i in range(12):
    for tag in ("A", "B", "B", "A", "A") if i%2==0 else ("B", "A", "A", "B", "A"):
        rows=one(prior if tag=="A" else candidate)
        destination = aa if tag=="A" and len(aa[0])==i else old if tag=="A" else new
        for j, v in enumerate(rows):
            destination[j].append(v)
for name, control, a, b in zip(names,aa,old,new):
    c,x,y=map(median,(control,a,b))
    print(f"{name:>16}: {x:.1f} -> {y:.1f} TSC ticks/call, {100*(y/x-1):+.1f}%; A/A {100*(c/x-1):+.1f}%")
