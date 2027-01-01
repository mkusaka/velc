#!/usr/bin/env bash
set -euo pipefail
source tools/env.sh
export PATH=$ROOT/tools/with-crates:$PATH
w=$(mktemp -d); trap 'rm -rf "$w"' EXIT
M=$MUSL_PREFIX/lib; S=$ROOT/target/velc
"$MUSL_PREFIX/bin/musl-gcc" -O2 -ffreestanding -fno-builtin -Wall -Wextra -Werror -fno-pie -c tests/scan80/policy-probe.c -o "$w/probe.o"
velc-with rustc --cfg velc_fp_exact_ieee --crate-name velc_strtod --edition 2024 --crate-type lib -Copt-level=3 -Cpanic=abort -Crelocation-model=pic -Ccodegen-units=1 -Cmetadata=velc --emit=obj crates/velc-strtod/src/standalone.rs --extern "vstd=$VERUS_DIR/libvstd.rlib" -L"dependency=$VERUS_DIR" -o "$w/ieee.o"
for tag in musl default exact; do
    lib=$S; archive=libvelc.a; args=()
    case $tag in musl) lib=$M; archive=libc.a;; exact) args=("$w/ieee.o");; esac
    ld -static -z noexecstack -Map="$w/$tag.map" -o "$w/$tag" "$lib/crt1.o" "$w/probe.o" "${args[@]}" "$lib/$archive"
    echo "== $tag"
    "$w/$tag"
    grep -F '__velc_scan_float80' "$w/$tag.map" | head -2 || true
done
"$MUSL_PREFIX/bin/musl-gcc" -O2 -ffreestanding -fno-builtin -Wall -Wextra -Werror -fno-pie -c tests/scan80/short-window.c -o "$w/window.o"
"$MUSL_PREFIX/bin/musl-gcc" -static "$w/window.o" -o "$w/window-musl"
ld -static -z noexecstack -o "$w/window-velc" "$S/crt1.o" "$w/window.o" "$S/libvelc.a"
"$w/window-musl" >"$w/window.ref"
"$w/window-velc" >"$w/window.velc"
diff -u "$w/window.ref" "$w/window.velc"
[[ $(wc -l <"$w/window.ref") == 792 ]]
echo 'PASS 792 long and short %Lf input records'
for mode in 0 1; do
    "$MUSL_PREFIX/bin/musl-gcc" -O2 -ffreestanding -fno-builtin -Wall -Wextra -Werror -fno-pie -DEXACT_POLICY="$mode" -c tests/scan80/policy.c -o "$w/policy.o"
    args=(); [[ $mode != 1 ]] || args=("$w/ieee.o")
    ld -static -z noexecstack -o "$w/policy$mode" "$S/crt1.o" "$w/policy.o" "${args[@]}" "$S/libvelc.a"
    r=0; "$w/policy$mode" || r=$?; echo "policy $mode status $r"
done
