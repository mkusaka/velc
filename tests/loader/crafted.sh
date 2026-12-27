#!/usr/bin/env bash
# Objects and programs that no linker writes, or seldom, next to musl.
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"; cd "$ROOT"
python3 -B tests/loader/crafted.py --cc "$MUSL_PREFIX/bin/musl-gcc" --musl "$MUSL_SO" --velc "$(realpath "${1:-target/velc}")/libc.so"
