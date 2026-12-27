#!/usr/bin/env bash
set -euo pipefail
source "$(dirname -- "${BASH_SOURCE[0]}")/env.sh"
ls "$TOOLS"
rm -rf "$OUT/border"
python3 proto/border/run.py "$OUT/border" "$TOOLS"
