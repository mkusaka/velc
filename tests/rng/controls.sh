set -euo pipefail
scratch=$1
if [[ $(uname -m) == aarch64 ]]; then
 v=$VERUS
 flags=(-Ctarget-feature=-outline-atomics)
else
 v=$VERUS_DIR
 flags=()
fi
python3 verification/static.py --makers
python3 - "$scratch" <<'PY'
from pathlib import Path
import sys,shutil
sys.path.insert(0,'verification')
import static
root=Path(sys.argv[1])/'controls'
shutil.copytree('crates',root)
def change(unit,a,b):
 p=root/f'velc-{unit}/src/standalone.rs'
 text=p.read_text();assert a in text
 p.write_text(text.replace(a,b,1))
change('mntent','SCRATCH.enter()', 'unsafe { SCRATCH.enter_leaf() }')
try: static.check_makers(root)
except SystemExit as e:
 assert 'velc-mntent/src/standalone.rs' in str(e) and "'enter_leaf': 1" in str(e)
 print('CONTROL rejected second site:',e)
else: raise AssertionError('second caller accepted')
change('random','        live.leave();\n        return p;', '        return p;')
change('process','__velc_random_fork_gate(false);','if result != 0 { __velc_random_fork_gate(false); }')
PY
crates=(python3 tools/crates.py --out "$scratch/deps" --verus "$v")
"${crates[@]}" --plain
"${crates[@]}" --imports rustc >"$scratch/imports"
mapfile -t imports <"$scratch/imports"
gcc -O2 -std=c11 -fno-builtin -fno-pie -fno-stack-protector -nostdinc -isystem "$MUSL/include" -c tests/random/smoke.c -o "$scratch/check.o"
lib=$NEW/libvelc.a; if [[ ! -e $lib ]]; then lib=$NEW/libc.a; fi
check() {
 local name=$1 expected=$2 code=0; shift 2
 gcc -static -no-pie -nostdlib -o "$scratch/$name" "$NEW/crt1.o" "$scratch/check.o" "$@" -Wl,--start-group "$lib" -lgcc -lgcc_eh -Wl,--end-group
 local start=$SECONDS
 timeout 10 "$scratch/$name" || code=$?
 echo "CONTROL $name status=$code expected=$expected elapsed=$((SECONDS-start))"
 if [[ $expected == 124 ]]; then (( SECONDS-start >= 9 )); fi
 test "$code" = "$expected"
}
check correct 59
for unit in random process; do
 rustc --edition 2024 --crate-name "velc_$unit" --crate-type lib --emit=obj -Cpanic=abort -Copt-level=3 -Crelocation-model=pic "${flags[@]}" "${imports[@]}" --extern "vstd=$v/libvstd.rlib" -L "dependency=$v" -o "$scratch/$unit.o" "$scratch/controls/velc-$unit/src/standalone.rs"
 check "$unit-broken" 124 "$scratch/$unit.o"
done
