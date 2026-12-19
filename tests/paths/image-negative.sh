#!/usr/bin/env bash
# These are verifier-only counterexamples. No mutated binary is run.
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT";source verification/stage_sources.sh
tmp=$(mktemp -d);trap 'rm -rf -- "$tmp"' EXIT
for mode in frame literal duplicate;do
 unit=ffi;crate=velc;edition=2021
 case "$mode" in
 frame) module=path;file=crates/velc-path/src/scans.rs;;
 literal) module=path;file=crates/velc-path/src/lib.rs;;
 duplicate) unit=dup;crate=velc_dup;edition=2024;module="";file=crates/velc-dup/src/standalone.rs;;
 esac
 src=$(stage_verifier_sources "$tmp/$mode" "$unit")
 python3 - "$tmp/$mode/$file" "$mode" <<'PY'
from pathlib import Path
import sys
p=Path(sys.argv[1]);s=p.read_text()
a,b={'frame':('fill_byte(c,i,0);','fill_byte(c,i,1);'),
     'literal':('assert(dir_dot(a,n as int));\n        return PathResult{p:literal(false)','assert(dir_dot(a,n as int));\n        return PathResult{p:literal(true)'),
     'duplicate':('scans::fill_byte(&mut view,n,0);','scans::fill_byte(&mut view,n,1);')}[sys.argv[2]]
assert s.count(a)==1;p.write_text(s.replace(a,b))
PY
 root="$src/lib.rs";[[ $unit == ffi ]]||root="$src/standalone.rs"
 opts=();if [[ -n $module ]];then opts=(--verify-module "$module");fi
 if verus --compile --output-json "${opts[@]}" --crate-name "$crate" --crate-type lib --edition "$edition" -Cpanic=abort -Copt-level=3 --emit obj -o "$tmp/$mode.o" "$root" >"$tmp/$mode.json" 2>"$tmp/$mode.err";then exit 1;fi
 test ! -e "$tmp/$mode.o";if ! grep -F "${file#crates/}:" "$tmp/$mode.err" >/dev/null;then cat "$tmp/$mode.err";exit 1;fi;grep -F "${file#crates/}:" "$tmp/$mode.err" >/dev/null;grep -Eq 'postcondition not satisfied|assertion failed' "$tmp/$mode.err"
 python3 - "$tmp/$mode.json" <<'PY'
import json,sys
d=json.load(open(sys.argv[1]))['verification-results'];assert d.get('success') is not True and d['errors']>0 and not d['encountered-vir-error']
PY
 echo "PASS libgen/duplicate image $mode mutation rejected by actual adapter before object emission"
done
