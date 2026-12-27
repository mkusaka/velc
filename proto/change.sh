#!/usr/bin/env bash
set -euo pipefail
source "$(dirname -- "${BASH_SOURCE[0]}")/env.sh"
bash proto/digest.sh "$OUT/tool"
python3 proto/change.py "$OUT/change" "$TOOLS" "$OUT/tool/virdigest/target/release/virdigest"
if [[ $MACHINE == aarch64 ]]; then
    echo "== the shipped units, one after the other"
    time python3 tools/aarch64/verify.py --out "$OUT/shipped" --verus "$TOOLS" --jobs 1 cancel tsd wait thread_sync_extra thread
fi
