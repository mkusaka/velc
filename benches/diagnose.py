#!/usr/bin/env python3
"""Describe per-key medians from run.py; do not weight cases as a program."""
import argparse
import csv
from collections import defaultdict
import statistics

p = argparse.ArgumentParser(description=__doc__)
p.add_argument("summary", type=argparse.FileType("r"))
a = p.parse_args()
cases = defaultdict(dict)
for r in csv.DictReader(a.summary):
    key = tuple(r[i] for i in ("op", "pattern", "size", "src_off", "dst_off"))
    cases[key][r["backend"]] = float(r["median_ns_call"])
for op in sorted({k[0] for k in cases}):
    print(op)
    for reference in ("glibc", "musl", "velc-prior"):
        ratios = [d[reference] / d["velc"] for k, d in cases.items()
                  if k[0] == op and "velc" in d and reference in d]
        if ratios:
            print(f"  {reference}/velc median case ratio {statistics.median(ratios):.3f}; "
                  f"velc >10% faster in {sum(x > 1.10 for x in ratios)}, "
                  f">10% slower in {sum(x < 1/1.10 for x in ratios)} / {len(ratios)}")
    for key in [(op, pattern, str(n), sa, da)
                for pattern, sa, da in (("disjoint", "0", "0"), ("equal", "0", "0"),
                                        ("first-different", "0", "0"), ("last-different", "0", "0"),
                                        ("overlap-left-1", "1", "0"), ("overlap-right-1", "0", "1"))
                for n in (64, 256, 4096, 65536, 1048576)]:
        if key in cases:
            stats = " ".join(f"{b}={cases[key][b]:.2f}" for b in ("glibc", "musl", "velc-prior", "velc")
                             if b in cases[key])
            print(f"  {key[1]} {key[2]}B ({key[3]}, {key[4]}), ns/call: {stats}")
