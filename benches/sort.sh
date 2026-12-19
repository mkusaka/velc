#!/usr/bin/env bash
# Use exact same data and externally timed comparisons; alternate provider order.
set -euo pipefail
source "$(dirname "$0")/../tools/env.sh"
cd "$ROOT"
out=${1:-target/bench-sort-$(date -u +%Y%m%dT%H%M%SZ)}
prior=${2:-}
cpu=${CPU:-$(awk '/^Cpus_allowed_list:/{split($2,a,/[-,]/);print a[1]}' /proc/self/status)}
samples=${SAMPLES:-7}
[[ "$samples" =~ ^[1-9][0-9]*$ && "$cpu" =~ ^[0-9]+$ ]]
mkdir "$out"
out=$(realpath "$out")
ref=9fa28ece75d8a2191de7c5bb53bed224c5947417
[[ $(git -C "$MUSL_SRC" rev-parse 'refs/tags/v1.2.6^{commit}') == "$ref" ]]
[[ $(git -C "$MUSL_SRC" rev-parse HEAD) == "$ref" ]]
flags=(-std=gnu11 -O2 -Wall -Wextra -Werror -fno-builtin)
cc "${flags[@]}" benches/sort.c -ldl -o "$out/glibc"
"$MUSL_PREFIX/bin/musl-gcc" "${flags[@]}" benches/sort.c -o "$out/musl"
cp target/velc/libvelc.so "$out/velc.so"
providers=(glibc musl velc)
if [[ -n $prior ]]; then
    cp "$prior" "$out/prior.so"
    providers+=(prior)
fi
{
    grep -m1 'model name' /proc/cpuinfo
    echo "Pinned CPU: $cpu"
    getconf GNU_LIBC_VERSION
    echo "musl ref: $ref"
    echo "musl libc.so sha256: $(sha256sum "$MUSL_SO"|cut -d' ' -f1)"
    (cd "$out"; sha256sum glibc musl *.so)
} >"$out/metadata.txt"
echo 'implementation,repeat,items,width,kind,ns' >"$out/raw.csv"
for ((i=0;i<samples;i++)); do
    for ((k=0;k<${#providers[@]};k++)); do
        index=$(( i%2 == 0 ? k : ${#providers[@]}-1-k ))
        label=${providers[index]}
        case "$label" in
            musl) command=("$MUSL_SO" "$out/musl") ;;
            glibc) command=("$out/glibc") ;;
            *) command=("$out/glibc" "$out/$label.so") ;;
        esac
        taskset -c "$cpu" "${command[@]}" | sed "s/^/$label,$((i+1)),/" >>"$out/raw.csv"
    done
done
python3 - "$out" "$samples" "${providers[@]}" <<'PY'
from pathlib import Path
import csv, statistics, sys
from collections import defaultdict
out,n,*providers=sys.argv[1:]
out=Path(out)
profiles=("random","ascending","descending","same","few")
data=defaultdict(dict)
with (out/"raw.csv").open() as f:
    for row in csv.DictReader(f):
        key=tuple(int(row[k]) for k in ["items","width","kind"])
        provider=row["implementation"]
        repeats=data[(provider,*key)]
        ordinal=int(row["repeat"])
        if ordinal in repeats:raise ValueError("duplicate timing")
        repeats[ordinal]=float(row["ns"])
if len(data)!=len(providers)*4*3*5 or any(set(v)!=set(range(1,int(n)+1)) for v in data.values()):
    raise ValueError("incomplete or mixed benchmark")
with (out/"medians.csv").open("w") as f:
    writer=csv.writer(f,lineterminator="\n")
    writer.writerow(["items","width","profile",*providers])
    for _,size,width,kind in sorted(k for k in data if k[0]=="glibc"):
        writer.writerow([size,width,profiles[kind],*[
            round(statistics.median(data[(s,size,width,kind)].values()),3) for s in providers]])
print("PASS sort benchmark: 60 matched workloads x", n, "repeats x", len(providers), "providers")
PY
