#!/usr/bin/env bash
# Prove and compile all crates, with both compilers. SHOWN is how much of the errors to print.
set -euo pipefail
source "$(dirname -- "${BASH_SOURCE[0]}")/env.sh"
python3 proto/build.py --out "$OUT/build" --vstd "$TOOLS" --verus "$TOOLS" "$@"
