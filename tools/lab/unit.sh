#!/usr/bin/env bash
# usage: unit.sh "UNITS" [COMMAND]   an empty first argument means every unit
source "$(dirname -- "${BASH_SOURCE[0]}")/vm.sh"
bash "$root/tools/lab/push.sh" tree
guest "units=${1?UNITS}" "command=${2:-}" <<'E'
set -eu
lab=$PWD verus=$(realpath verus)
export VERUS_Z3_PATH=$verus/z3 MUSL=$lab/ref/musl-prefix SDK=$lab/sdk
cd tree
# The first build needs every unit.
built=$units
[ -e ../objs/build.json ] || built=
python3 tools/aarch64/verify.py --out ../verify --verus "$verus" --jobs 5 $units || {
    for u in $units; do grep -h -A12 '^error' "../verify/$u.verus.log" || :; done; exit 1; }
python3 tools/aarch64/build.py --out ../objs --verus "$verus" $built
python3 tools/aarch64/build.py --lint --out ../lint --verus "$verus" $units
python3 tools/aarch64/sdk.py --objects ../objs --prefix ../sdk
[ -z "$command" ] || bash -c "$command"
E
