#!/usr/bin/env bash
# Compare the legacy-page paths in both native layouts.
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
        before=$work/base/target/velc after=$PWD/target/velc
        musl=$MUSL_PREFIX verus=$VERUS_DIR source_tree=$MUSL_SRC
        bash tests/static.sh "$after" pool iconv ;;
    'Linux aarch64')
        verus=$(realpath -- "${VERUS:?}") refs=${REFS:?}
        "$work/base/tools/aarch64/check.sh" "$work/before" "$refs" "$verus" library
        tools/aarch64/check.sh "$work/after" "$refs" "$verus" library
        before=$work/before/sdk/lib after=$work/after/sdk/lib
        musl=$refs/musl-prefix source_tree=$refs/musl
        python3 tests/aarch64/gaps/run.py --musl "$musl" --velc "$after" charsets ;;
    *) echo 'needs native Linux' >&2; exit 2 ;;
esac
python3 crates/velc-iconv/src/generate.py "$source_tree" --check
bash tests/iconv/unicode.sh "$after" "$musl"
python3 tests/fuzz/run.py replay iconv --shipped --musl "$musl" --velc "$after" --work "$work/fuzz" --verus "$verus"
for side in prior candidate; do
    lib=$before
    if [[ $side == candidate ]]; then lib=$after; fi
    echo "iconv-pair: $side"
    python3 tests/archive/survey.py "$musl" "$lib" iconv
done
python3 benches/stdio-calls/run.py --work "$work/timing" --musl "$musl" --paired --rounds 48 \
    --source benches/iconv/bench.c prior="$before" candidate="$after"
