#!/usr/bin/env bash
set -euo pipefail
if [[ $(uname -m) == aarch64 ]]; then
    export VELC_REFS=$REFS PATH="$VERUS:$PATH"
    tools/aarch64/check.sh "$WORK/run" "$REFS" "$VERUS" library
    lib=$WORK/run/sdk/lib
    musl=$REFS/musl-prefix
else
    source tools/env.sh
    python3 tools/lab/quick.py
    bash tools/quick-build.sh default
    lib=$ROOT/target/velc
    musl=$MUSL_PREFIX
fi
out=$(mktemp -d); trap 'rm -rf "$out"' EXIT
"$musl/bin/musl-gcc" -O2 -Wall -Wextra -Werror -fno-pie -c tests/fuzz/regex-time.c -o "$out/common.o"
archive=$lib/libvelc.a; if [[ ! -f $archive ]]; then archive=$lib/libc.a; fi
link() { gcc -static -no-pie -nostdlib -o "$out/$1" "$2" "$out/common.o" -Wl,--start-group "$3" -lgcc -lgcc_eh -Wl,--end-group; }
link velc "$lib/crt1.o" "$archive"
link musl "$musl/lib/crt1.o" "$musl/lib/libc.a"
for c in 0 1 2 3 4 5; do
    lengths=(3 3 4 5 3 8)
    for ((n=0;n<=lengths[c];n++)); do
        for tag in velc musl; do
            printf 'REGEX_TIME %s %s %s: ' "$c" "$n" "$tag"
            timeout -k 1s 4s "$out/$tag" "$c" "$n" || printf 'stopped (%s)\n' "$?"
        done
    done
done
