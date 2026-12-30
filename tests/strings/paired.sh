#!/usr/bin/env bash
# Report only string proof-map rows and diagnostics from this native build.
set -euo pipefail
log=$(mktemp)
notice() {
    python3 - "$log" <<'PY'
from pathlib import Path
import sys
text = Path(sys.argv[1]).read_text()[-31000:]
for i in range(0, len(text), 3100):
    print('::notice title=result %02d::' % (i//3100) + text[i:i+3100].replace('%','%25').replace('\r','%0D').replace('\n','%0A'))
PY
    rm -f "$log"
}
trap notice EXIT
export CARGO_NET_OFFLINE=false CARGO_TARGET_DIR=$PWD/target/ledger
{
    for tool in tools/ledger/ledger.py verification/proof_map.py verification/contracts.py tests/contracts/table.py; do
        python3 "$tool"
    done
    git diff --stat -- docs/porting tests/contracts
    grep -E '^(strcpy|stpcpy|strrchr|rindex|strstr|wcslen|wcschr|wcscmp)[[:space:]]' docs/porting/proof-map.tsv
} >"$log" 2>&1
