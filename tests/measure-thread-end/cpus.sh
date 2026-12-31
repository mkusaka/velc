#!/usr/bin/env bash
# The key fixture under 1, 2 and 4 processors, beside as many busy processes.
set -uo pipefail
if [[ $(uname -m) == aarch64 ]]; then lib=$SDK/lib; else lib=$SDK; fi
bad=0
for n in 1 2 4; do
    (($(nproc) >= n)) || { echo "SKIP $n processors"; continue; }
    noise=()
    for ((i = 0; i < n; i++)); do taskset -c "0-$((n - 1))" python3 -c 'while 1: pass' & noise+=($!); done
    for round in 1 2 3 4 5; do
        taskset -c "0-$((n - 1))" python3 tests/aarch64/threads/run.py --musl "$MUSL" --velc "$lib" --out target/cpus keys || { bad=1; echo "BAD keys $n"; }
    done
    for side in musl velc; do
        echo "LINE $n $side: $(taskset -c "0-$((n - 1))" timeout 120 target/cpus/keys-$side 2>&1 | grep -a -e 'round without' -e 'no slots' | tr '\n' ' ')"
    done
    kill "${noise[@]}"
    echo "DONE $n processors"
done
exit $bad
