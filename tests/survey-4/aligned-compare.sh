#!/usr/bin/env bash
set -euo pipefail
arch=$(uname -m)
base=${1:?baseline SHA}
tmp=$(mktemp -d)
paths=(crates/velc-alloc/src/{allocator.rs,pool_logic.rs})
for f in "${paths[@]}"; do cp "$f" "$tmp/${f##*/}"; done
restore() { for f in "${paths[@]}"; do cp "$tmp/${f##*/}" "$f"; done; }
trap 'restore; rm -rf "$tmp"' EXIT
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
git fetch -q --depth=1 origin "$base"
for f in "${paths[@]}"; do git show "$base:$f" > "$f"; done
build; stash baseline; restore
python3 -Bu tests/survey-4/aligned-page.py "$tmp/baseline" "$tmp/candidate" "$MUSL"
if [[ ${FOCUSED:-0} != 1 ]]; then
    python3 -Bu tests/survey-4/speed122.py "$tmp/baseline" "$tmp/candidate" "$MUSL"
fi
