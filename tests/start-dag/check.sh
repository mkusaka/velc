#!/bin/bash
set -euo pipefail;source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT";core=$(realpath "${1:-target/velc}");python3 tests/start-dag/graph.py "$MUSL_PREFIX/bin/musl-gcc" "$MUSL_SO" "$core/libc.so" tests/start-dag
