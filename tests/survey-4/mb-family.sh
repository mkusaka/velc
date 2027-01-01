#!/usr/bin/env bash
set -euo pipefail
arch=$(uname -m)
base=${1:?baseline}
tmp=$(mktemp -d)
path=crates/velc-mb/src/lib.rs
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
printf 'AB_BASE %s\n' "$base"
git log -1 --format='AB_SOURCE %P'
version=$("$MUSL/lib/libc.so" 2>&1 || :)
grep -Fx 'Version 1.2.6' <<<"$version"
sha256sum "$MUSL/lib/libc.a"
build
stash candidate
if [[ $arch == aarch64 ]]; then
    git fetch -q --depth=1 origin "$base"
    git show "$base:$path" > "$path"
    build
    stash baseline
    cp "$tmp/saved.rs" "$path"
else
    ln -s candidate "$tmp/baseline"
fi
python3 -Bu tests/survey-4/mb-family.py "$tmp/baseline" "$tmp/candidate" "$MUSL"
