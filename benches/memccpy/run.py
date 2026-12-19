import csv
import io
import random
import statistics as st
import subprocess
import sys
from collections import defaultdict

cpu = sys.argv[1]
names = ["old", "aa", "v2"]
data = defaultdict(lambda: defaultdict(list))
rng = random.Random(948242)
columns = ["n", "layout", "mode", "iters", "tsc"]
with open("samples.csv", "w", newline="") as f:
    writer = csv.writer(f)
    writer.writerow(["round", "order", "implementation"] + columns)
    for cycle in range(3):
        base = rng.sample(names, len(names))
        for i in range(len(names)):
            ordered = base[i:] + base[:i]
            if cycle % 2:
                ordered.reverse()
            for order, name in enumerate(ordered):
                out = subprocess.check_output(["taskset", "-c", cpu, "build/" + name], text=True)
                rows = list(csv.DictReader(io.StringIO(out)))
                assert len(rows) == 68, (name, len(rows))
                keys = set()
                for row in rows:
                    n, layout, mode, iters, tsc = map(int, (row[c] for c in columns))
                    k = n, layout, mode
                    assert k not in keys and iters > 0 and tsc > 0
                    keys.add(k)
                    data[k][name].append(tsc/iters)
                    writer.writerow([cycle*len(names)+i, order, name, n, layout, mode, iters, tsc])
with open("summary.csv", "w", newline="") as f:
    writer = csv.writer(f)
    writer.writerow(["n", "layout", "mode"] + names + [
        "AA_median_percent", "AB_median_percent", "AB_paired_median_pct",
        "AB_paired_25th_pct", "AB_paired_75th_pct", "AA_paired_25th_pct", "AA_paired_75th_pct"])
    for k, v in sorted(data.items()):
        assert all(len(v[name]) == 9 for name in names)
        med = [st.median(v[name]) for name in names]
        aa = 100*(med[1]/med[0]-1)
        ab = 100*(med[2]/med[0]-1)
        paired = [100*(b/a-1) for a,b in zip(v["old"],v["v2"])]
        bounds = st.quantiles(paired, n=4)
        aa_bounds = st.quantiles([100*(b/a-1) for a,b in zip(v["old"],v["aa"])], n=4)
        writer.writerow([*k, *(f"{x:.3f}" for x in [*med, aa, ab, st.median(paired), bounds[0], bounds[2], aa_bounds[0], aa_bounds[2]])])
