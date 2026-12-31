#!/usr/bin/env bash
set -euo pipefail
scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT
source tools/env.sh
export MUSL=$MUSL_PREFIX SDK=$PWD/target/velc
survey=ac7869c7e740e1eaa2cb4455dc9478c62393be84fa13cf92d77c03a8277ed77c
git fetch --no-tags --depth=1 origin "$survey"
git archive "$survey":tests/slice-survey bench.c run.py | tar xf - -C "$scratch"
cp tests/strtod/decimal-profile.{c,py} "$scratch"
cd "$scratch"
python3 decimal-profile.py
