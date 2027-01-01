#!/usr/bin/env bash
set -euo pipefail
arch=$(uname -m)
base=d0fcd164a322a7981fcbdc1ac162cd0497e72bfa98d21601a32d29d7a25a0fe1
if [[ $arch == aarch64 ]]; then
    export VELC_REFS=$REFS PATH="$VERUS:$PATH" MUSL="$REFS/musl-prefix" SDK="$WORK/run/sdk"
    mkdir -p "$WORK/run/log"
    exec > >(tee "$WORK/run/log/wide-budget-pairs.log") 2>&1
    tools/aarch64/check.sh "$WORK/run" "$REFS" "$VERUS" library
    lib="$SDK/lib"
else
    source tools/env.sh
    export MUSL=$MUSL_PREFIX SDK=$ROOT/target/velc
    python3 tools/lab/quick.py
    bash tools/quick-build.sh default
    lib="$SDK"
fi
printf 'AB_BASE %s\nAB_SOURCE ' "$base"
git cat-file -p HEAD | awk '/^parent / {print $2; exit}'
version=$("$MUSL/lib/libc.so" 2>&1 || :)
grep -Fx 'Version 1.2.6' <<<"$version"
sha256sum "$MUSL/lib/libc.a"
bash tests/wcsstr-single/check.sh "$lib"
bash tests/two-way-budget/check.sh "$lib"
work=$(mktemp -d)
paths=(crates/velc-string/src/{wide.rs,verified_find.rs,wide_two_way.rs})
restore() {
    for path in "${paths[@]}"; do cp "$work/${path##*/}" "$path"; done
}
trap 'restore; rm -rf "$work"' EXIT
mkdir "$work/new"
for path in "${paths[@]}"; do cp "$path" "$work/${path##*/}"; done
for f in crt1.o libc.a libvelc.a; do if [[ -f $lib/$f ]]; then cp -L "$lib/$f" "$work/new/$f"; fi; done
git fetch -q --depth=1 origin "$base"
diff -u <(printf '%s\n' "${paths[@]}" | sort) <(git diff --name-only "$base" -- crates | sort)
for path in "${paths[@]}"; do
    if git cat-file -e "$base:$path" 2>/dev/null; then git show "$base:$path" > "$path"; else rm "$path"; fi
done
if [[ $arch == aarch64 ]]; then
    tools/aarch64/check.sh "$work/base" "$REFS" "$VERUS" library
    old="$work/base/sdk/lib"
    archive=libc.a
else
    bash tools/quick-build.sh default
    old=$SDK
    archive=libvelc.a
fi
restore
for fn in memmem strstr strcasestr; do
    for owner in "$old" "$work/new"; do
        member=$(nm -A --defined-only "$owner/$archive" | awk -F: -v fn="$fn" '$NF ~ (" [Tt] " fn "$") && !seen++ {print $(NF-1)}')
        test -n "$member"
        ar p "$owner/$archive" "$member" > "$work/$(basename "$owner").$fn.o"
        objcopy -j '.text*' -O binary "$work/$(basename "$owner").$fn.o" "$work/$(basename "$owner").$fn.text"
    done
    if cmp -s "$work/$(basename "$old").$fn.o" "$work/new.$fn.o"; then status=identical; else status=different; fi
    if cmp -s "$work/$(basename "$old").$fn.text" "$work/new.$fn.text"; then text=identical; else text=different; fi
    printf 'BYTE_MEMBER %s %s text=%s\n' "$fn" "$status" "$text"
done
if [[ $arch == aarch64 ]]; then loop=first_tail; else loop=first_short; fi
for owner in "$old" "$work/new"; do
    member=$(nm -A -C --defined-only "$owner/$archive" 2>/dev/null | awk -F: -v f="velc::strings::wide::$loop" 'index($0," "f)==length($0)-length(f) && !seen++ {print $2}')
    test -n "$member"
    ar p "$owner/$archive" "$member" > "$work/$(basename "$owner").short.o"
    objcopy -j '.text*' -O binary "$work/$(basename "$owner").short.o" "$work/$(basename "$owner").short.text"
    test -s "$work/$(basename "$owner").short.text"
done
if cmp -s "$work/$(basename "$old").short.text" "$work/new.short.text"; then status=identical; else status=different; fi
printf 'SHORT_LOOP %s %s\n' "$loop" "$status"
if [[ $status == different ]]; then
    for owner in "$(basename "$old")" new; do
        printf 'SHORT_OBJECT %s %s\n' "$loop" "$owner"
        objdump -drC "$work/$owner.short.o"
    done
fi
WIDE_SHAPES=1 WIDE_ALT_LAYOUT=1 python3 -u tests/survey-4/compare-paired.py "$old" "$work/new" "$MUSL"
printf 'AB_DONE %s\n' "$arch"
