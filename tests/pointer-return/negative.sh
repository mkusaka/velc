#!/usr/bin/env bash
# These are verifier-only counterexamples. No wrong pointer is dereferenced.
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT";source verification/stage_sources.sh
tmp=$(mktemp -d);trap 'rm -rf -- "$tmp"' EXIT
for mode in origin width env;do
 unit=ffi;crate=velc;edition=2021
 case "$mode" in
 origin) module=memory::extra;file=crates/velc-mem/src/extra.rs;;
 width) module=strings::wide;file=crates/velc-string/src/wide.rs;;
 env) unit=rt;crate=velc_runtime;edition=2024;module=environment;file=crates/velc-rt/src/environment.rs;;
 esac
 src=$(stage_verifier_sources "$tmp/$mode" "$unit")
 python3 - "$tmp/$mode/$file" "$mode" <<'PY'
from pathlib import Path
import sys
p=Path(sys.argv[1]);s=p.read_text()
a,b={'origin':('p.with_addr((p as usize).wrapping_add(i))','core::ptr::null_mut::<c_void>().with_addr((p as usize).wrapping_add(i))'),
     'width':('let delta=(i as u128)*4u128;','let delta=(i as u128)*2u128;'),
     'env':('p.with_addr((p as usize).wrapping_add(n))','p.with_addr((p as usize).wrapping_add(n ^ 1))')}[sys.argv[2]]
assert s.count(a)==1;p.write_text(s.replace(a,b))
PY
 root="$src/lib.rs";[[ $unit == ffi ]]||root="$src/standalone.rs"
 if verus --compile --output-json --verify-module "$module" --crate-name "$crate" --crate-type lib --edition "$edition" -Cpanic=abort -Copt-level=3 --emit obj -o "$tmp/$mode.o" "$root" >"$tmp/$mode.json" 2>"$tmp/$mode.err";then exit 1;fi
 test ! -e "$tmp/$mode.o";grep -F "${file#crates/}:" "$tmp/$mode.err" >/dev/null;grep -Eq 'postcondition not satisfied|assertion failed' "$tmp/$mode.err"
 python3 - "$tmp/$mode.json" <<'PY'
import json,sys
d=json.load(open(sys.argv[1]))['verification-results'];assert d.get('success') is not True and d['errors']>0 and not d['encountered-vir-error']
PY
 echo "PASS pointer-return $mode mutation rejected by actual adapter before object emission"
done
