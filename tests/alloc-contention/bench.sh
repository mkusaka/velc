#!/usr/bin/env bash
# Optional side-by-side throughput, never a correctness/CI threshold. Paths
# are caller-supplied independently built local velc artifact directories.
set -euo pipefail;source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT"
base=$(realpath "${1:?pre-sharding native artifact directory}");current=$(realpath "${2:-target/velc}")
d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
"$MUSL_PREFIX/bin/musl-gcc" -std=c11 -O2 -fno-builtin-malloc -fno-builtin-free -c tests/alloc-contention/benchmark.c -o "$d/app.o"
for ent in "before $base" "after $current";do read -r n p <<<"$ent";ld -static -z noexecstack "$p/crt1.o" "$d/app.o" "$p/libvelc.a" -o "$d/$n";done
cp "$d/before" "$d/same";cmp "$d/before" "$d/same"
"$MUSL_PREFIX/bin/musl-gcc" -static "$d/app.o" -pthread -o "$d/musl";cc -no-pie "$d/app.o" -pthread -o "$d/glibc"
python3 tests/alloc-contention/bench.py "$d" "${REPEATS:-13}"
