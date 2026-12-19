import itertools
import json
import random
import statistics
import subprocess
import sys

cpu, output, rounds = sys.argv[1:]
rng = random.Random(53053)
owners = ["old", "aa", "new", "musl", "glibc"]
cases = list(itertools.product((16, 128, 4096, 32768, 1048576), range(2)))
groups = {case: [] for case in cases}

with open(output, "x", encoding="utf-8") as f:
    for j in range(int(rounds)):
        rng.shuffle(cases)
        for n, mode in cases:
            shuffled = owners[:]
            rng.shuffle(shuffled)
            row = {}
            for owner in shuffled:
                row[owner] = list(map(int, subprocess.check_output(
                    ["taskset", "-c", cpu, "./" + owner, str(n), str(mode)], timeout=20
                ).split()))
            if len({result[1] for result in row.values()}) != 1:
                raise RuntimeError(f"semantic digest mismatch: {(n, mode, row)}")
            f.write(json.dumps([j, n, mode, row]) + "\n")
            f.flush()
            groups[n, mode].append(row)

print("bytes mode median_us_per_MiB(old,A/A,new,musl,glibc) paired_change_pct(A/A,new)")
for (n, mode), rows in sorted(groups.items()):
    # The C harness measures 15 warm CPU-time passes of nearly 1MiB each.
    med = [round(statistics.median(row[x][0] for row in rows) / 15 / 1000, 1) for x in owners]
    rat = [round(statistics.median(100 * (row[x][0] / row["old"][0] - 1) for row in rows), 1)
           for x in ("aa", "new")]
    print(n, mode, med, *rat)
