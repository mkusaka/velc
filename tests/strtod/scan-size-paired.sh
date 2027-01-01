#!/usr/bin/env bash
# Compare the candidate with the integration base and the original scan pin.
set -euo pipefail
scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT
base=6f7e6747fab860f7ddb42747a709283790cc6973e84701147f5e2d9f8335bdc4
prior=6f7e6747fab860f7ddb42747a709283790cc6973e84701147f5e2d9f8335bdc4
survey=ac7869c7e740e1eaa2cb4455dc9478c62393be84fa13cf92d77c03a8277ed77c
git fetch --no-tags --depth=1 origin "$base" "$prior" "$survey"
git archive "$survey":tests/slice-survey bench.c run.py | tar xf - -C "$scratch"
cp tests/strtod/pair.py "$scratch"
export TRIAL=bracket-scan-size
case $(uname -m) in
x86_64)
    source tools/env.sh
    export PATH=$PWD/tools/with-crates:$PATH MUSL=$MUSL_PREFIX SDK=$PWD/target/velc
    ;;
aarch64) : "${MUSL:?}" "${SDK:?}" "${VERUS:?}" "${REFS:?}" "${WORK:?}" ;;
*) exit 2 ;;
esac
for ref in "$base" "$prior"; do
    src=$scratch/$ref
    [[ ! -d $src ]] || continue
    mkdir "$src"
    git archive "$ref" | tar xf - -C "$src"
    if [[ $(uname -m) == x86_64 ]]; then
        (cd "$src"; python3 tools/lab/quick.py; bash tools/quick-build.sh default)
    else
        (cd "$src"; tools/aarch64/check.sh "$src/out" "$REFS" "$VERUS" library)
    fi
done
if [[ $(uname -m) == x86_64 ]]; then
    export BASE=$scratch/$base/target/velc PRIOR=$scratch/$prior/target/velc
    prior_objs=$PRIOR current_objs=$SDK
else
    export BASE=$scratch/$base/out/sdk/lib PRIOR=$scratch/$prior/out/sdk/lib
    prior_objs=$scratch/$prior/out/objs current_objs=$WORK/run/objs
fi
size "$prior_objs"/{strtod,scan}.o "$current_objs"/{strtod,scan}.o
sha256sum "$prior_objs"/{strtod,scan}.o "$current_objs"/{strtod,scan}.o
bash tests/strtod/ring-matrix.sh
"$MUSL/bin/musl-gcc" -O2 -fno-builtin -fno-pie -Wall -Wextra -Werror -c tests/strtod/nearest-search.c -o "$scratch/search.o"
cp tests/strtod/nearest-search.py "$scratch"
cd "$scratch"
python3 nearest-search.py inputs
for provider in main candidate musl; do
    case "$provider" in
        main) dir=$PRIOR; archive=$dir/libvelc.a;;
        candidate) dir=$SDK; archive=$dir/libvelc.a;;
        musl) dir=$MUSL/lib; archive=$dir/libc.a;;
    esac
    ld -static -z noexecstack -o "$provider-nearest" "$dir/crt1.o" search.o "$archive"
    "./$provider-nearest" <nearest-inputs.txt >"$provider-nearest.bin"
done
python3 nearest-search.py compare

head -n 594 nearest-inputs.txt >replacement-neighbors.txt
mv replacement-neighbors.txt nearest-inputs.txt
for pc in 0 2; do
    for provider in main candidate musl; do
        "./$provider-nearest" "$pc" <nearest-inputs.txt >"$provider-nearest.bin"
    done
    echo "DIRECTED_NONCANONICAL_PC $pc"
    python3 nearest-search.py compare
done