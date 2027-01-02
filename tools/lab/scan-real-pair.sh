#!/usr/bin/env bash
# Compare floating input in two native layouts and with pinned musl.
set -euo pipefail
base=${1:?expected baseline SHA}
mode=${2:-}
[[ $# -le 2 && ( -z $mode || $mode == decimal-window ) && $base =~ ^([0-9a-f]{40}|[0-9a-f]{64})$ ]] || exit 2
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
        before=$work/base/target/velc after=$PWD/target/velc musl=$MUSL_PREFIX verus=$VERUS_DIR
        VELC_TEST_OUT=$work/scan80 bash tests/scan80/portable.sh
        VELC_TEST_OUT=$work/strtold bash tests/strtold/portable-check.sh
        if [[ $mode == decimal-window ]]; then bash tests/static.sh "$after" pool scan; fi ;;
    'Linux aarch64')
        verus=$(realpath -- "${VERUS:?}") refs=${REFS:?}
        "$work/base/tools/aarch64/check.sh" "$work/before" "$refs" "$verus" library
        tools/aarch64/check.sh "$work/after" "$refs" "$verus" library
        before=$work/before/sdk/lib after=$work/after/sdk/lib musl=$refs/musl-prefix
        if [[ $mode != decimal-window ]]; then
            for name in scan strtod; do
                cmp "$work/before/objs/$name.o" "$work/after/objs/$name.o"
            done
            cmp "$before/libc.a" "$after/libc.a"
            echo 'AArch64 scan and strtod objects and archive are identical'
        fi
        python3 tests/aarch64/scan/run.py --musl "$musl" --velc "$after" ;;
    *) echo 'needs native Linux' >&2; exit 2 ;;
esac
python3 tests/fuzz/run.py replay scanf strtod --shipped --musl "$musl" --velc "$after" --work "$work/fuzz" --verus "$verus"
for side in prior candidate; do
    lib=$before
    if [[ $side == candidate ]]; then lib=$after; fi
    echo "scan-real-pair: $side"
    python3 tests/archive/survey.py "$musl" "$lib" fscanf sscanf strtod strtold wcstod
done
status=0
python3 benches/stdio-calls/run.py --work "$work/timing" --musl "$musl" --paired --rounds 48 \
    --source benches/scan-real/bench.c prior="$before" candidate="$after" || status=$?
if [[ $(uname -m) == x86_64 ]]; then
    for exe in "$work"/timing/{prior,candidate}-{0,20}; do
        [[ -f $exe ]] || continue
        echo "scan-real-pair: ${exe##*/} text symbols"
        nm -S --defined-only --demangle=auto "$exe" | awk \
            '$NF ~ /^(v?sscanf|__velc_scan_float(80)?)$/ || /conversion_rational|::numeric$/'
    done
fi
exit "$status"
