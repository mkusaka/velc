#!/usr/bin/env bash
set -euo pipefail
arch=$(uname -m)
base=${1:?baseline SHA}
tmp=$(mktemp -d)
paths=(crates/velc-{bessel0,besseln}/src/binary64_aarch64.rs)
for i in "${!paths[@]}"; do cp "${paths[i]}" "$tmp/saved-$i.rs"; done
restore() { for i in "${!paths[@]}"; do cp "$tmp/saved-$i.rs" "${paths[i]}"; done; }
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
code=0
if [[ $arch == aarch64 && ${CHECK_MATH:-0} == 1 ]]; then
    python3 tests/aarch64/math/compare.py --musl "$MUSL" --objects "$WORK/run/objs" --out "$tmp/math" j0 j1 y0 y1 jn yn || code=1
fi
git fetch -q --depth=1 origin "$base"
for path in "${paths[@]}"; do git show "$base:$path" > "$path"; done
build; stash baseline; restore
python3 -Bu tests/survey-4/bessel-row.py "$tmp/baseline" "$tmp/candidate" "$MUSL" || code=1
exit "$code"
