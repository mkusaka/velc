#!/bin/sh
# Paired AArch64 long double and floating input tests; run natively on Linux.
# usage: run.sh MUSL_PREFIX OBJECT_DIR WORK_DIR [core|strtod|scan|math]...
# OBJECT_DIR holds quad.o, strtod.o and scan.o from tools/aarch64/build.py.
# VERUS is the directory of the pinned Verus; "core" needs its libvstd.rlib.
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
	strtod) paired strtod "${COUNT:-40000}" "$objects/strtod.o" ;;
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
