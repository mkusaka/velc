#!/usr/bin/env bash
# Compare the candidate with the integration base and the original scan pin.
set -euo pipefail
scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT
base=e12c51e9f865f1e6559ded5865400c02812124eaae4e8679ada1fbbf9e99124b
prior=7ddfcd87dc9a0d56dc00b6e0a01e733d9c7a17bf727895bc01e5c310b0587800
survey=ac7869c7e740e1eaa2cb4455dc9478c62393be84fa13cf92d77c03a8277ed77c
git fetch --no-tags --depth=1 origin "$base" "$prior" "$survey"
git archive "$survey":tests/slice-survey bench.c run.py | tar xf - -C "$scratch"
cp tests/strtod/pair.py "$scratch"
export TRIAL=bracket-hexword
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
if [[ -f tests/strtod/hex-stage-check.c ]]; then
    gcc -std=c11 -O2 -Wall -Wextra -Werror -fno-builtin -fno-pie -nostdinc -isystem "$MUSL/include" \
        -c tests/strtod/hex-stage-check.c -o "$scratch/stage.o"
    for variant in prior candidate wrong; do
        src=crates/velc-strtod/src/binary80.S
        [[ "$variant" != prior ]] || src="$scratch/$prior/$src"
        fixture="$scratch/$variant-stage.S"
        {
            printf '.intel_syntax noprefix\n.globl __velc_hex80_stage\n'
            awk '/^\.section \.text\.__velc_hex80_stage,/{emit=1} emit{print} /^\.size __velc_hex80_stage,/{emit=0; found++} END{if(found!=1) exit 1}' "$src"
            printf '.section .note.GNU-stack,"",@progbits\n'
        } >"$fixture"
        if [[ "$variant" == wrong ]]; then
            python3 - "$fixture" <<'PY'
from pathlib import Path
import sys
p = Path(sys.argv[1])
s = p.read_text()
assert s.count('fsubrp st(1),st(0)') == 1
p.write_text(s.replace('fsubrp st(1),st(0)', 'fsubp st(1),st(0)'))
PY
        fi
        exe="${fixture%.S}"
        gcc -static -no-pie -nostdlib -o "$exe" "$SDK/crt1.o" "$scratch/stage.o" "$fixture" \
            -Wl,--start-group "$SDK/libvelc.a" -lgcc -lgcc_eh -Wl,--end-group
        "$exe" >"$exe.out"
        test "$(tail -n 1 "$exe.out")" = records=24000
    done
    cmp "$scratch/prior-stage.out" "$scratch/candidate-stage.out"
    if cmp -s "$scratch/prior-stage.out" "$scratch/wrong-stage.out"; then
        echo 'Reversed subtraction was not detected' >&2
        exit 1
    fi
    echo 'x87 stage equivalence: 24000 result, status, and rounding records matched; reversed subtraction differed'
fi
cd "$scratch"
python3 pair.py
