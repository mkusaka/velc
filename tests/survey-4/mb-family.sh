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
git fetch -q --depth=1 origin "$base"
git show "$base:$path" > "$path"
build
stash baseline
cp "$tmp/saved.rs" "$path"
archive=libvelc.a
if [[ $arch == aarch64 ]]; then archive=libc.a; fi
for f in wcstombs wcsrtombs mbstowcs mbsrtowcs mbsnrtowcs; do
    for owner in baseline candidate; do
        ar="$tmp/$owner/$archive"
        member=$(nm -A --defined-only "$ar" 2>/dev/null | awk -F: -v fn="$f" '$NF ~ (" [Tt] " fn "$") && !seen++ { print $(NF-1) }')
        test -n "$member"
        ar p "$ar" "$member" > "$tmp/$owner.o"
        objcopy -j '.text*' -O binary "$tmp/$owner.o" "$tmp/$owner.text"
    done
    if cmp -s "$tmp/baseline.text" "$tmp/candidate.text"; then status=identical; else status=different; fi
    printf 'MB_TEXT %s %s\n' "$f" "$status"
done
python3 -Bu tests/survey-4/mb-family.py "$tmp/baseline" "$tmp/candidate" "$MUSL"
