import argparse
from fractions import Fraction
import hashlib
import json
import math
import os
from pathlib import Path
import random
import statistics
import subprocess

p = argparse.ArgumentParser()
p.add_argument("--cpu", type=int, required=True)
p.add_argument("--samples", type=int, default=13)
p.add_argument("--passes", type=int, default=12)
p.add_argument("--seed", type=int, default=532026)
p.add_argument("--corpus", type=int, required=True)
a = p.parse_args()
if a.samples < 11 or a.passes < 1:
    raise ValueError("use at least eleven samples and positive passes")
os.sched_setaffinity(0, {a.cpu})
names = {"A": "baseline", "A2": "baseline", "S55": "baseline-s55", "B": "optimized", "musl": "musl", "glibc": "glibc"}
bands = ("small", "medium", "huge", "mixed")
ops = ("sinl", "cosl", "sincosl")

def run(binary, b, o, passes, mode):
    return subprocess.check_output([f"./{binary}", str(b), str(o), str(passes), mode, str(a.corpus)],
                                   env={"LC_ALL": "C"}, timeout=60)

def values(blob):
    for i in range(0, len(blob), 10):
        m = int.from_bytes(blob[i:i+8], "little")
        exp = int.from_bytes(blob[i+8:i+10], "little")
        e = exp & 0x7fff
        if e == 0:
            assert m == 0 and exp == 0
            yield Fraction(0), 0
        else:
            assert 0 < e <= 16383 and m >> 63 == 1
            sign = -1 if exp >> 15 else 1
            yield sign * Fraction(m, 1 << (16383+63-e)), sign

def fnv(blob):
    h = 14695981039346656037
    for byte in blob:
        h = ((h ^ byte) * 1099511628211) % (1 << 64)
    return f"{h:016x}"

def compare(m, g):
    delta = Fraction(0)
    different = 0
    for (mv, ms), (gv, gs) in zip(values(m), values(g), strict=True):
        assert ms == gs and abs(mv) <= 1 and abs(gv) <= 1
        err = abs(mv-gv)
        assert err <= abs(mv)*Fraction(1, 1 << 57)
        different += err != 0
        if mv:
            delta = max(delta, err/abs(mv))
    return {"different_components":different, "max_relative":float(delta)}

root = Path.cwd()
rows = []
expected = {}
validation = []
for b, band in enumerate(bands):
    prior = {}
    for o, op in enumerate(ops):
        blobs = {name:run(binary,b,o,1,"raw")
                 for name,binary in names.items() if name!="A2"}
        assert all(len(v)==4096*20 for v in blobs.values())
        assert blobs["A"]==blobs["musl"]==blobs["B"]==blobs["S55"]
        for name, blob in blobs.items():
            parsed = list(values(blob))
            assert all(abs(x)<=1 for x,s in parsed)
            if o<2:
                assert all(y==0 for y,s in parsed[1::2])
                prior[name,o] = parsed[::2]
            else:
                for i, ((s, ss),(c, cs)) in enumerate(zip(parsed[::2], parsed[1::2],strict=True)):
                    assert abs(s*s+c*c-1) <= Fraction(1,1<<59)
                    for t, value in enumerate((s,c)):
                        prev, _ = prior[name,t][i]
                        assert abs(value-prev) <= abs(prev)*Fraction(1,1<<57)
        validation.append(dict(band=band, op=op, **compare(blobs["musl"],blobs["glibc"]),
                               sha256={name:hashlib.sha256(blob).hexdigest()
                                       for name,blob in blobs.items()}))
        for name in names:
            expected[b,o,name]=fnv(blobs["A" if name=="A2" else name])
(root/"validation.json").write_text(json.dumps(validation, indent=2)+"\n")

rng = random.Random(a.seed)
with (root/"rounds.jsonl").open("w") as out:
    for i in range(a.samples):
        workloads = [(b,o) for b in range(len(bands)) for o in range(3)]
        rng.shuffle(workloads)
        for b,o in workloads:
            order = list(names)
            rng.shuffle(order)
            timings = {}
            for name in order:
                elapsed, n, digest = run(names[name],b,o,a.passes,"timed").decode().split()
                assert int(n)==4096*a.passes and int(elapsed)>0
                assert digest==expected[b,o,name]
                timings[name] = dict(elapsed_ns=int(elapsed), calls=int(n), digest=digest)
            row = dict(round=i, band=bands[b], op=ops[o], order=order, timings=timings)
            rows.append(row)
            out.write(json.dumps(row)+"\n")
            out.flush()

def summary(values):
    q1, _, q3 = statistics.quantiles(values,n=4,method="inclusive")
    return [round(n,2) for n in (statistics.median(values),q1,q3)]

for band in bands:
    for op in ops:
        group=[r["timings"] for r in rows if r["band"]==band and r["op"]==op]
        t={name:[g[name]["elapsed_ns"]/g[name]["calls"] for g in group] for name in names}
        print(band, op, "ns/call", {name:summary(v) for name,v in t.items()})
        print("  paired % (relative to reference):",
              {f"A/{ref}":summary([100*(u/v-1) for u,v in zip(t["A"],t[ref],strict=True)])
               for ref in ("A2","musl","glibc")})
        print("  B paired %:", {ref:summary([100*(u/v-1) for u,v in zip(t["B"],t[ref],strict=True)]) for ref in ("A","A2","S55","musl","glibc")})
