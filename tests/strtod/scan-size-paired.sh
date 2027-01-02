#!/usr/bin/env bash
# Compare the candidate with the integration base and the original scan pin.
set -euo pipefail
scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT
base=92d7ab43e32831e1ddda94e8575b9d55277fc2b76f9074250f04a128fd77391f
prior=92d7ab43e32831e1ddda94e8575b9d55277fc2b76f9074250f04a128fd77391f
survey=ac7869c7e740e1eaa2cb4455dc9478c62393be84fa13cf92d77c03a8277ed77c
git fetch --no-tags --depth=1 origin "$base" "$prior" "$survey"
git archive "$survey":tests/slice-survey bench.c run.py | tar xf - -C "$scratch"
cp tests/strtod/pair.py "$scratch"
export RING80_19=1 EXTRA_COHORTS=1 NUMERIC_COHORTS=1 TRIAL=bracket-scan-size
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
for side in "$prior_objs" "$current_objs"; do
    size -A "$side/strtod.o" | awk '$1==".eh_frame"{print "UNWIND",$2}'
    readelf -wf "$side/strtod.o" | awk '/ FDE /{n++} END{print "FDE",n}'
done
objcopy -R .eh_frame "$prior_objs/strtod.o" "$scratch/old-code.o"
objcopy -R .eh_frame "$current_objs/strtod.o" "$scratch/new-code.o"
if cmp -s "$scratch/old-code.o" "$scratch/new-code.o"; then echo 'IDENTICAL except compiler frame information'; else echo 'CODEGEN DIFFERENCE outside frame information'; fi
size "$prior_objs"/{strtod,scan}.o "$current_objs"/{strtod,scan}.o
sha256sum "$prior_objs"/{strtod,scan}.o "$current_objs"/{strtod,scan}.o
cd "$scratch"
python3 pair.py
cp "$ROOT/tests/strtod/pair-alt.py" .
python3 pair-alt.py
