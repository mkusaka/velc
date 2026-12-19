#!/bin/bash
set -euo pipefail;source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT";r=$(realpath "${1:-target/velc}")
python3 tests/start-forest/check.py "$MUSL_PREFIX/bin/musl-gcc" "$MUSL_SO" "$r/libc.so" tests/start-forest
python3 tests/start-forest/limits.py "$MUSL_PREFIX/bin/musl-gcc" "$MUSL_SO" "$r/libc.so" tests/start-forest
