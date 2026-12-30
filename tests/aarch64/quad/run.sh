#!/bin/sh
# Paired AArch64 long double and floating input tests; run natively on Linux.
# usage: run.sh MUSL_PREFIX OBJECT_DIR WORK_DIR [core|strtod|scan|math]...
# OBJECT_DIR holds quad.o, strtod.o and scan.o from tools/aarch64/build.py.
# VERUS is the directory of the pinned Verus; core and strtod need its libvstd.rlib.
# SEED and COUNT override the fixed defaults of the random samples.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
musl=$1 objects=$2 work=$3
shift 3
[ $# -gt 0 ] || set -- core strtod scan math
mkdir -p "$work"
cc() {
	"$musl/bin/musl-gcc" -static -std=gnu11 -O1 -frounding-math -fno-builtin \
		-Wall -Wno-unknown-pragmas -Wno-unused-function ${SEED:+-DSEED=$SEED} "$@"
}
# Rounded results can hide a wrong low limb. Require the live lookup to fail at build time.
factor_control() {
	d=$(mktemp -d "$work/factors.XXXXXX")
	cp "$here"/../../../crates/velc-quad/src/soft.rs "$here"/../../../crates/velc-quad/src/exact.rs "$d"
	cp "$here"/../../../crates/velc-strtod/src/scaled.rs "$d"
	printf '%s\n' '#![no_std]' '#![allow(dead_code)]' 'mod soft;' 'mod scaled;' >"$d/check.rs"
	build_factor() {
		rustc --edition 2024 --crate-type=lib -Cpanic=abort --emit=obj \
			--extern "vstd=${VERUS:?directory of Verus}/libvstd.rlib" -L "dependency=$VERUS" \
			"$d/check.rs" -o "$d/$1.o"
	}
	build_factor good
	test -s "$d/good.o"
	python3 - "$d/scaled.rs" <<'PY'
from pathlib import Path
import sys
p = Path(sys.argv[1])
s = p.read_text()
old = 'blocks[i / 14], correction[i]'
assert s.count(old) == 1
p.write_text(s.replace(old, 'blocks[i / 14], correction[i / 14]'))
PY
	if build_factor wrong >"$d/wrong.log" 2>&1; then
		echo 'wrong composed-factor correction index compiled' >&2
		exit 1
	fi
	test ! -e "$d/wrong.o"
	grep -F 'error[E0080]' "$d/wrong.log" | grep -Fq 'assertion failed: got.m[k] == full[i].m[k]'
	echo 'Composed factors: wrong correction index rejected by the exact limb check'
}
status=0
paired() {
	name=$1 count=$2
	shift 2
	cc "$here/$name.c" -o "$work/$name-musl"
	cc "$here/$name.c" "$@" -o "$work/$name-velc"
	"$work/$name-musl" "$work/$name-musl.bin" "$count" &
	"$work/$name-velc" "$work/$name-velc.bin" "$count"
	wait $!
	python3 "$here/compare.py" "$work/$name-musl.bin" "$work/$name-velc.bin" 1 fmal || status=1
}
for group; do
	echo "== $group"
	case $group in
	core)
		rustc --crate-name shim --edition 2024 --crate-type=lib -Cpanic=abort -Copt-level=3 \
			-Ccodegen-units=1 --emit=obj --extern "vstd=${VERUS:?directory of Verus}/libvstd.rlib" \
			-L "dependency=$VERUS" -o "$work/shim.o" "$here/core_shim.rs"
		cc "$here/core.c" "$work/shim.o" -o "$work/core"
		"$work/core" "${COUNT:-1000000}" || status=1 ;;
	strtod)
		factor_control
		paired strtod "${COUNT:-40000}" "$objects/strtod.o" ;;
	scan) paired scan "${COUNT:-20000}" "$objects/scan.o" "$objects/strtod.o" ;;
	math)
		paired math "${COUNT:-15000}" "$objects/quad.o" "$objects/strtod.o"
		echo "exact fmal check, musl:"
		python3 "$here/check_fma.py" "$work/math-musl.bin" || :
		echo "exact fmal check, velc:"
		python3 "$here/check_fma.py" "$work/math-velc.bin" || status=1 ;;
	esac
done
exit $status
