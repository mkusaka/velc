#!/usr/bin/env bash
# A planned subset can be green while the full surface remains explicitly red.
set -euo pipefail
source "$(dirname "$0")/env.sh"
cd "$ROOT"
dir=${1:-target/velc}
out=$(mktemp -d "$dir/audit.XXXXXXXX")
abi/tools/snapshot_reference.sh "$MUSL_SRC" "$MUSL_PREFIX" "$out/reference"
diff -u abi/musl/layout-x86_64.tsv "$out/reference/layout-static.tsv"
abi/tools/abi_surface.py manifest --label "velc $dir" --static "$dir/libvelc.a" \
  --dynamic "$dir/libc.so" > "$out/candidate.json"
abi/tools/abi_surface.py manifest --label "hosted primitive DSO" \
  --dynamic "$dir/libvelc.so" > "$out/hosted.json"
rc=0
abi/tools/abi_surface.py compare "$out/reference/symbols.json" "$out/candidate.json" > "$out/gaps.json" || rc=$?
if ((rc>1)); then exit "$rc"; fi
python3 - "$out" <<'PY'
from pathlib import Path
import json,sys
out=Path(sys.argv[1])
gaps=json.loads((out/'gaps.json').read_text())
candidate=json.loads((out/'candidate.json').read_text())
hosted=json.loads((out/'hosted.json').read_text())['surfaces']['dynamic']
pure=set(Path("abi/musl/hosted.txt").read_text().split())
dynamic=candidate["surfaces"]["dynamic"]["symbols"]
if (set(hosted["symbols"])!=pure or
        any(hosted["symbols"][n]!=dynamic.get(n) for n in pure)):
    raise SystemExit("hosted primitive subset does not match the owned interpreter")
print(f"hosted primitive DSO: {len(pure)} matching public names")
# Weak, so that a static program can replace some of the malloc family.
weak=set("aligned_alloc calloc free malloc_usable_size memalign posix_memalign realloc reallocarray valloc".split())
def only_weak(change):
    old,new=change['reference'],change['candidate']
    return [[r[0],'WEAK',*r[2:]] for r in old]==new and all(r[1]=='GLOBAL' for r in old)
for mode in ('static','dynamic'):
    info=gaps["surfaces"][mode]
    names=set(candidate['surfaces'][mode]['symbols'])
    expected=set(Path(f'abi/musl/{mode}.txt').read_text().split())
    if expected != names:
        raise SystemExit(f"{mode}: expected but missing: {expected-names}, unexpected: {names-expected}")
    if weak!={n for n,change in info['changed'].items() if n in weak and only_weak(change)}:
        raise SystemExit(f"{mode}: the malloc family is not weak")
    info['changed']={n:change for n,change in info['changed'].items() if n not in weak}
    if info['extra'] or info['changed'] or info.get('dynamic_metadata_changed'):
        raise SystemExit(f"{mode}: unexpected symbol/metadata mismatches: {info['extra']}, {info['changed']}, {info.get('dynamic_metadata_changed')}")
    n=info["candidate_symbols"]; ref=info["reference_symbols"]
    print(f"{mode} defined-symbol subset: {n}/{ref}; still missing {len(info['missing'])}")
print("FULL_SYMBOL_SURFACE_PASS =",gaps['symbol_surface_pass'])
PY
coargs=()
# Always validate a claimed complete required partition against the actual DSO.
selected=$(python3 - "$dir/sdk-build-inputs.json" <<'PYPROFILE'
import json,sys
print(json.load(open(sys.argv[1]))["profile"])
PYPROFILE
)
if [[ $selected == stdio-musl126 ]]; then coargs+=(--no-reference-splits); fi
if [[ ${REQUIRE_FULL_ABI:-0} == 1 ]]; then coargs+=(--require-exact); fi
python3 abi/tools/coaddress.py --self-test
python3 abi/tools/coaddress.py "${coargs[@]}" "$MUSL_PREFIX/lib/libc.so" "$dir/libc.so" \
  abi/musl/coaddress-splits.txt "$out/coaddress.json"
printf '%s\n' "$out" > "$dir/latest-audit"
if [[ ${REQUIRE_FULL_ABI:-0} == 1 ]]; then exit "$rc"; fi

