#!/usr/bin/env bash
set -uo pipefail
out=$(mktemp)
bash tools/lab/diagnose.sh "$@" >"$out" 2>&1
code=$?
tail -c 14000 "$out" | split -b 3500 - "$out."
for f in "$out".*; do echo "::notice title=result ${f##*.}::$(awk '{gsub(/%/,"%25");printf "%s%%0A",$0}' "$f")"; done
exit "$code"
