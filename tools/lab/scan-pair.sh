#!/usr/bin/env bash
# Run the same scan caller, controls and timings against both native archives.
set -euo pipefail
base=${1:?expected baseline SHA}
[[ $# == 1 && $base =~ ^([0-9a-f]{40}|[0-9a-f]{64})$ ]] || exit 2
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
        musl=$MUSL_PREFIX
        before=$work/base/target/velc after=$PWD/target/velc
        VELC_SCAN_IN_ARCHIVE=1 VELC_TEST_OUT=$work/diff bash tests/scan-float/portable-check.sh ;;
    'Linux aarch64')
        verus=$(realpath -- "${VERUS:?}") refs=${REFS:?}
        "$work/base/tools/aarch64/check.sh" "$work/before" "$refs" "$verus" library
        tools/aarch64/check.sh "$work/after" "$refs" "$verus" library
        before=$work/before/sdk/lib after=$work/after/sdk/lib musl=$refs/musl-prefix
        python3 tests/aarch64/scan/run.py --musl "$musl" --velc "$after" ;;
    *) echo 'needs native Linux' >&2; exit 2 ;;
esac
python3 tests/fuzz/run.py replay scanf --shipped --musl "$musl" --velc "$after" --work "$work/fuzz"
for side in prior candidate; do
    lib=$before
    if [[ $side == candidate ]]; then lib=$after; fi
    echo "scan-pair: $side"
    python3 tests/archive/survey.py "$musl" "$lib" fscanf sscanf strtod strtold wcstod
done
python3 benches/stdio-calls/run.py --work "$work/timing" --musl "$musl" --paired --rounds 48 \
    prior="$before" candidate="$after" --only fscanf/ sscanf/
