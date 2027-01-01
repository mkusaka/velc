#!/usr/bin/env bash
set -euo pipefail
arch=$(uname -m)
base=${1:?baseline SHA}
tmp=$(mktemp -d)
paths=(crates/velc-rt/src/{lib.rs,loaded.rs,startup_checks.rs} crates/velc-thread_unit/src/{standalone.rs,state.rs})
for f in "${paths[@]}"; do cp "$f" "$tmp/$(echo "$f" | tr / -)"; done
restore() { for f in "${paths[@]}"; do cp "$tmp/$(echo "$f" | tr / -)" "$f"; done; }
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
version=$("$MUSL/lib/libc.so" 2>&1 || :)
grep -Fx 'Version 1.2.6' <<<"$version"
git log -1 --format='START_SOURCE %P'
printf 'START_BASE %s\n' "$base"
build
stash candidate
git fetch -q --depth=1 origin "$base"
for f in "${paths[@]}"; do git show "$base:$f" > "$f"; done
build
stash baseline
restore
python3 -Bu tests/survey-4/startup-split.py "$tmp/candidate" "$MUSL" "$tmp/baseline"
