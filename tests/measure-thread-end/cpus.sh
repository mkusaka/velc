#!/usr/bin/env bash
# The thread fixtures and the forks under 1, 2 and 4 processors, both libraries beside each other.
set -uo pipefail
if [[ $(uname -m) == aarch64 ]]; then lib=$SDK/lib; else lib=$SDK; fi
bad=0
for n in 1 2 4; do
    (($(nproc) >= n)) || { echo "SKIP $n processors"; continue; }
    for round in 1 2 3; do
        taskset -c "0-$((n - 1))" python3 tests/aarch64/threads/run.py --musl "$MUSL" --velc "$lib" --out target/cpus keys aio_reuse timer_async || { bad=1; echo "BAD threads $n"; }
    done
    taskset -c "0-$((n - 1))" python3 tests/aarch64/gaps/run.py --musl "$MUSL" --velc "$lib" --jobs 1 forks || { bad=1; echo "BAD forks $n"; }
    echo "DONE $n processors"
done
exit $bad
