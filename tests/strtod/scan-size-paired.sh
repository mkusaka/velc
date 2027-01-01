#!/usr/bin/env bash
set -euo pipefail
if [[ $(uname -m) == x86_64 ]]; then
    source tools/env.sh
    export MUSL=$MUSL_PREFIX SDK=$PWD/target/velc
fi
python3 tests/strtod/link-parity-survey.py
