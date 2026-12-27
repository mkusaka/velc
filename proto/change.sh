#!/usr/bin/env bash
set -euo pipefail
source "$(dirname -- "${BASH_SOURCE[0]}")/env.sh"
bash proto/digest.sh "$OUT/tool"
python3 proto/change.py "$OUT/change" "$TOOLS" "$OUT/tool/virdigest/target/release/virdigest"
