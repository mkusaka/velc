#!/usr/bin/env bash
# Compare the candidate with the integration base and the original scan pin.
set -euo pipefail
scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT
base=22be48c3a9277c33efa304fb33dd5c8cf91d381dde0d741420c7d24fe918c343
prior=22be48c3a9277c33efa304fb33dd5c8cf91d381dde0d741420c7d24fe918c343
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
cmp "$prior_objs/scan.o" "$current_objs/scan.o"
python3 tests/strtod/ring-x86-path.py "$prior_objs/strtod.o" "$current_objs/strtod.o"
"$MUSL/bin/musl-gcc" -O2 -Wall -Wextra -Werror -fno-pie -fno-builtin \
    -c tests/strtod/ring-x86-profile.c -o "$scratch/profile.o"
for side in main draft; do
    sdk=$PRIOR
    [[ $side != draft ]] || sdk=$SDK
    ld -static -z noexecstack -o "$scratch/profile-$side" "$sdk/crt1.o" "$scratch/profile.o" "$sdk/libvelc.a"
done
"$MUSL/bin/musl-gcc" -static -no-pie "$scratch/profile.o" -o "$scratch/profile-musl"
python3 tests/strtod/ring-x86-sample.py "$scratch/profile-main" "$scratch/profile-draft" "$scratch/profile-musl"
