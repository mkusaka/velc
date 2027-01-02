#!/usr/bin/env bash
set -euo pipefail
if [[ $(uname -m) == x86_64 ]]; then
    source tools/env.sh
    export MUSL=$MUSL_PREFIX SDK=$PWD/target/velc
fi
LINK_SIZE_DETAIL=1 LINK_SIZE_ONLY="fscanf sscanf strtod strtold regex printf snprintf" python3 tests/strtod/link-parity-survey.py
