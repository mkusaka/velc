#!/usr/bin/env bash
# run.sh [--lock] [REGEX]: build the shipped libc.so of this machine's processor
# and compare it with musl in Alpine roots (compare.py). For a CI runner: it needs
# the environment of tools/lab/work.sh (tasks "script" and "command").
set -euo pipefail
cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../../.."
if [[ $(uname -m) == aarch64 ]]; then
    tools/aarch64/check.sh "$WORK/run" "$REFS" "$VERUS" library
    lib=$WORK/run/sdk/lib/libc.so musl=$REFS/musl-prefix/lib/libc.so
else
    source tools/env.sh
    python3 tools/lab/quick.py
    bash tools/quick-build.sh default
    lib=$PWD/target/velc/libc.so musl=$MUSL_PREFIX/lib/libc.so
fi
exec python3 -B -u tests/apps/alpine/compare.py --velc "$lib" --musl "$musl" --work "${TMPDIR:-/tmp}/velc-alpine" "$@"
