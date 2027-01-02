#!/usr/bin/env bash
set -euo pipefail
arch=$(uname -m)
base=${1:?baseline SHA}
tmp=$(mktemp -d)
path=crates/velc-stdio/src/wide_streams.rs
cp "$path" "$tmp/saved.rs"
trap 'cp "$tmp/saved.rs" "$path"; rm -rf "$tmp"' EXIT
if [[ $arch == aarch64 ]]; then
    export VELC_REFS=$REFS PATH="$VERUS:$PATH" MUSL="$REFS/musl-prefix"
    build() { tools/aarch64/check.sh "$WORK/run" "$REFS" "$VERUS" library; }
    lib="$WORK/run/sdk/lib"
else
    source tools/env.sh
    MUSL=$MUSL_PREFIX
    python3 tools/lab/quick.py
    build() { bash tools/quick-build.sh default; }
    lib="$ROOT/target/velc"
fi
stash() {
    mkdir -p "$tmp/$1"
    for a in libc.a libvelc.a crt1.o; do if [[ -f $lib/$a ]]; then cp -L "$lib/$a" "$tmp/$1/$a"; fi; done
}
v=$("$MUSL/lib/libc.so" 2>&1 || :); grep -Fx 'Version 1.2.6' <<<"$v"
build; stash candidate
code=0
if [[ ${CHECK_WIDE:-0} == 1 ]]; then
    export MUSL_PREFIX=$MUSL
    bash tests/stdio-fgetws-step/check.sh "$lib" || code=1
    obj=$lib/stdio.o
    if [[ $arch == aarch64 ]]; then obj=$WORK/run/objs/stdio.o; fi
    python3 verification/entries.py "$arch" --print "$obj" | grep -E '^fgetws' || code=1
fi
git fetch -q --depth=1 origin "$base"
git show "$base:$path" > "$path"
build; stash baseline; cp "$tmp/saved.rs" "$path"
python3 -Bu tests/survey-4/fgetws-row.py "$tmp/baseline" "$tmp/candidate" "$MUSL" || code=1
exit "$code"
