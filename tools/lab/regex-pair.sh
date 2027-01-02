#!/usr/bin/env bash
# Native matched behavior and speed checks for a regex trial.
set -euo pipefail
base=${1:?expected baseline SHA}
mode=${2:-}
[[ $# -le 2 && ( -z $mode || $mode == wctype ) && $base =~ ^([0-9a-f]{40}|[0-9a-f]{64})$ ]] || exit 2
git cat-file -e "$base^{commit}" 2>/dev/null || git fetch --no-tags --depth=1 origin "$base"
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
mkdir "$work/base"
git archive "$base" | tar -x -C "$work/base"
case $(uname -sm) in
    'Linux x86_64')
        source tools/env.sh
        for tree in "$work/base" "$PWD"; do
            (cd "$tree"; python3 tools/lab/quick.py; bash tools/quick-build.sh default)
        done
        musl=$MUSL_PREFIX verus=$VERUS_DIR
        before=$work/base/target/velc after=$PWD/target/velc
        if cmp -s "$before/regex.o" "$after/regex.o"; then echo 'x86-64 regex objects are identical'; fi
        if cmp -s "$before/libvelc.a" "$after/libvelc.a"; then echo 'x86-64 archive bytes are identical'; fi
        for group in regex regex_cross; do bash tests/static.sh "$after" pool "$group"; done ;;
    'Linux aarch64')
        verus=$(realpath -- "${VERUS:?}") refs=${REFS:?}
        "$work/base/tools/aarch64/check.sh" "$work/before" "$refs" "$verus" library
        tools/aarch64/check.sh "$work/after" "$refs" "$verus" library
        before=$work/before/sdk/lib after=$work/after/sdk/lib musl=$refs/musl-prefix
        python3 tests/aarch64/regex/run.py --musl "$musl" --velc "$after" ;;
    *) echo 'needs native Linux' >&2; exit 2 ;;
esac
if [[ $mode == wctype ]]; then
    cc=$musl/bin/musl-gcc
    MUSL_CC="$cc" python3 crates/velc-wctype/source/generate.py --check
    archive=$after/libvelc.a
    if [[ ! -f $archive ]]; then archive=$after/libc.a; fi
    "$cc" -O2 -fno-builtin -fPIE -c tests/wctype/smoke.c -o "$work/wctype.o"
    "$cc" -static -no-pie "$work/wctype.o" -o "$work/wctype-musl"
    gcc -static -no-pie -nostdlib -o "$work/wctype-velc" "$after/crt1.o" "$work/wctype.o" \
        -Wl,--start-group "$archive" -lgcc -lgcc_eh -Wl,--end-group
    "$cc" -pie "$work/wctype.o" -o "$work/wctype-pie"
    wide_fixture() {
        local out=$1 status=0
        shift
        timeout 45 env -i "$@" >"$work/$out" || status=$?
        test "$status" = 53
        test "$(wc -c <"$work/$out")" = 17
    }
    wide_fixture musl-static "$work/wctype-musl"
    wide_fixture velc-static "$work/wctype-velc"
    wide_fixture musl-pie "$musl/lib/libc.so" "$work/wctype-pie"
    wide_fixture velc-pie "$after/libc.so" "$work/wctype-pie"
    for out in velc-static musl-pie velc-pie; do cmp "$work/musl-static" "$work/$out"; done
    echo 'PASS wide classification and case mapping: full Unicode in both locales, static and owned PIE'
fi
python3 tests/fuzz/run.py replay regex fnmatch --shipped --musl "$musl" --velc "$after" --work "$work/fuzz" --verus "$verus"
for side in prior candidate; do
    lib=$before
    if [[ $side == candidate ]]; then lib=$after; fi
    echo "regex-pair: $side"
    python3 tests/archive/survey.py "$musl" "$lib" regex
done
python3 benches/stdio-calls/run.py --work "$work/timing" --musl "$musl" --paired --rounds 48 \
    --source benches/regex/bench.c prior="$before" candidate="$after"
