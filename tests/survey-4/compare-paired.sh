#!/usr/bin/env bash
set -euo pipefail
arch=$(uname -m)
if [[ $arch == aarch64 ]]; then
    exec > >(tee "$WORK/run/log/slice-gap-compare.log") 2>&1
    export VELC_REFS=$REFS PATH="$VERUS:$PATH"
fi
export LC_ALL=C
base=801f0ce7c5fbc1904173014261d18c4520e99ada15f6ac340cfb8a3b4bdda75b
path=crates/velc-string/src/wide.rs
work=$(mktemp -d)
cp "$path" "$work/new.rs"
trap 'cp "$work/new.rs" "$path"; rm -rf "$work"' EXIT
printf 'AB_BASE %s\nAB_SOURCE ' "$base"
git cat-file -p HEAD | awk '/^parent / {print $2; exit}'
version=$("$MUSL/lib/libc.so" 2>&1 || :)
grep -Fx 'Version 1.2.6' <<<"$version"
sha256sum "$MUSL/lib/libc.a"
libs=$SDK
if [[ -f $SDK/lib/crt1.o ]]; then libs=$SDK/lib; fi
guard=0
bash tests/wcsstr-single/check.sh "$libs" || guard=$?
printf 'AB_GUARD_STATUS %s\n' "$guard"
mkdir "$work/new"
for f in crt1.o libc.a libvelc.a; do
    if [[ -f $libs/$f ]]; then cp -L "$libs/$f" "$work/new/$f"; fi
done
# Only wide.rs differs in the runtime sources; rebuild the pinned baseline in the same job.
git fetch -q --depth=1 origin "$base"
git diff --name-only "$base" -- crates/ | grep -Fx "$path"
test "$(git diff --name-only "$base" -- crates/)" = "$path"
git show "$base:$path" > "$path"
if [[ $arch == aarch64 ]]; then
    tools/aarch64/check.sh "$work/old" "$REFS" "$VERUS" library
    old="$work/old/sdk/lib"
else
    bash tools/quick-build.sh matrix
    old=$SDK
fi
cp "$work/new.rs" "$path"
for lib in "$old" "$work/new"; do
    sha256sum "$lib/crt1.o"
    for archive in libc.a libvelc.a; do
        if [[ -f $lib/$archive ]]; then sha256sum "$lib/$archive"; fi
    done
done
python3 -u tests/survey-4/compare-paired.py "$old" "$work/new" "$MUSL"
printf 'AB_DONE %s\n' "$arch"
SDK="$old" python3 -u tests/survey-4/family-symbols.py tests/survey-4/link-roots.tsv
exit "$guard"
