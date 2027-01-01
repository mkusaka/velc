#!/usr/bin/env bash
set -euo pipefail
arch=$(uname -m)
old=d0fcd164a322a7981fcbdc1ac162cd0497e72bfa98d21601a32d29d7a25a0fe1
step=5050dd58e58fe4008759556e09962e6c569463f6f3b930de6e84a2c183627d83
tmp=$(mktemp -d)
paths=(crates/velc-string/src/{wide.rs,wide_two_way.rs,verified_find.rs})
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
printf 'AB_BASE %s %s\n' "$old" "$step"
git log -1 --format='AB_SOURCE %P'
version=$("$MUSL/lib/libc.so" 2>&1 || :)
grep -Fx 'Version 1.2.6' <<<"$version"
sha256sum "$MUSL/lib/libc.a"
build
bash tests/wcsstr-single/check.sh "$lib"
bash tests/two-way-budget/check.sh "$lib"
stash new
for parent in "$step" "$old"; do
    git fetch -q --depth=1 origin "$parent"
    for f in "${paths[@]}"; do
        if git cat-file -e "$parent:$f" 2>/dev/null; then git show "$parent:$f" > "$f"; else rm "$f"; fi
    done
    build
    stash "$parent"
done
restore
python3 -Bu tests/survey-4/short-entry.py "$tmp/$old" "$tmp/new" "$MUSL" "$tmp/$step"
