#!/usr/bin/env bash
# Round-trip a push request without creating a commit or contacting the remote.
set -euo pipefail
git() {
    case $1 in
        symbolic-ref) echo work/test ;;
        rev-parse) echo head ;;
        commit-tree) echo "$6" >&2; echo commit ;;
        push) [[ $3 == commit:refs/heads/work/test-run/* ]] ;;
        *) return 1 ;;
    esac
}
export -f git
parse() {
    MESSAGE=$1 GITHUB_OUTPUT=/dev/stdout python3 - <<'PY'
import textwrap
from pathlib import Path
step = Path('.github/workflows/work.yml').read_text().split('shell: python\n        run: |\n', 1)[1]
exec(textwrap.dedent(step.split('\n      - uses:', 1)[0]))
PY
}
message=$(PARTS=2 tools/lab/run.sh x86_64 mutants wait sem 2>&1 >/dev/null)
[[ $(parse "$message") == $'arch=x86_64\ntask=mutants\nnames=wait sem\nparts=["0/2", "1/2"]' ]]
for arch in aarch64 x86_64; do
    message=$(tools/lab/run.sh "$arch" bounded aio::answers 2>&1 >/dev/null)
    [[ $(parse "$message") == $'arch='"$arch"$'\ntask=bounded\nnames=aio::answers\nparts=["0/1"]' ]]
done
for bad in 'other verify 1' 'x86_64 script 1' 'aarch64 command 1' 'aarch64 mutants 5' 'x86_64 verify 1 --all'; do
    if parse "$bad" 2>/dev/null; then exit 1; fi
done
