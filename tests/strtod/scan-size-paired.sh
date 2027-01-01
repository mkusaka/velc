#!/usr/bin/env bash
set -euo pipefail
source tools/env.sh
export PATH=$PWD/tools/with-crates:$PATH
D=$(mktemp -d)
trap 'rm -rf "$D"' EXIT
cargo nextest run --locked --offline --release --all-targets
SHARD=4/6 python3 tools/lab/commands.py . "$D/shard.json" 3 '^(?!.*(verification/(mutants[.]py|negative[.]sh)|scan-size-paired[.]sh))'
# The intentionally incomplete musl surface must still match the pinned project surface.
bash tools/audit.sh
python3 tests/fuzz/run.py check
for t in strtod scanf; do bash tests/fuzz/x86.sh replay "$t" --shipped --velc target/velc; done
if bash verification/negative.sh >"$D/negative" 2>&1; then
    printf '%s\n' 'Unexpected reviewed-source preflight pass on a work candidate' >&2
    exit 1
fi
grep -E 'unreviewed|not reviewed|review the changed' "$D/negative"
echo 'General negative suite stopped at the expected unreviewed-source preflight'
