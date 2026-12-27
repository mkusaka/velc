#!/usr/bin/env bash
# usage: x86.sh COMMAND [OPTION...]   run.py with the tools and the musl of this tree (make bootstrap refs)
set -euo pipefail
cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.."
# shellcheck source=tools/env.sh
source tools/env.sh
exec python3 tests/fuzz/run.py "$@" --musl "$MUSL_PREFIX" --verus "$VERUS_DIR" --work target/fuzz
