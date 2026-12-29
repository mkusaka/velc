#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT"
d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
cp -R crates/velc-thread/src "$d/src"
python3 - "$d/src/signal.rs" <<'PY'
from pathlib import Path
import sys
p=Path("crates/velc-thread/src/signal.rs")
s=p.read_text();before="let r = if interrupt == 0 { flags | RESTART } else { flags & !RESTART };"
assert s.count(before)==1
Path(sys.argv[1]).write_text(s.replace(before,"let r = if interrupt == 0 { flags | RESTART } else { 0u32 };"))
PY
if verus --output-json --compile --crate-name velc_thread --edition 2024 --crate-type lib --emit obj -Cpanic=abort -o "$d/bad.o" "$d/src/lib.rs" >"$d/report" 2>"$d/error";then exit 1;fi
test ! -e "$d/bad.o"
grep -Fq 'requires not satisfied' "$d/error"
grep -q "restart_edit" "$d/error"
python3 -c 'import json,sys;j=json.load(open(sys.argv[1]))["verification-results"];assert j["errors"]>0 and not j["success"] and not j["encountered-vir-error"]' "$d/report"
echo 'PASS XSI restart edit: unrelated disposition flags cannot be discarded'
