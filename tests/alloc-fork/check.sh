#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT"
core=$(realpath "${1:-target/velc}");cc="$MUSL_PREFIX/bin/musl-gcc"
d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
tools/velc-cc --velc-dynamic -std=c11 -O2 -Wall -Wextra -Werror -c tests/alloc-fork/fixture.c -o "$d/app.o"
"$cc" -static -no-pie "$d/app.o" -o "$d/musl"
ld -static -z noexecstack -Map="$d/map" "$core/crt1.o" "$d/app.o" "$core/libvelc.a" -o "$d/velc"
grep -Fq 'libvelc.a(allocator.o)' "$d/map";test -z "$(nm -u "$d/velc")"
"$cc" -pie "-Wl,--dynamic-linker,$d/provider" "$d/app.o" -o "$d/pair"
test "$(readelf -dW "$d/pair"|sed -n 's/.*NEEDED.*\[\(.*\)\].*/\1/p')" = libc.so
for a in musl velc;do for m in static dynamic;do
 exe="$d/$a";if [[ $m = dynamic ]];then so="$MUSL_SO";[[ $a = musl ]]||so="$core/libc.so";ln -sfn "$(realpath "$so")" "$d/provider";exe="$d/pair";fi
 timeout 60 env -i LC_ALL=C "$exe" >"$d/$a.$m" 2>"$d/$a.$m.err";test ! -s "$d/$a.$m.err";cmp "$d/musl.static" "$d/$a.$m"
done;done
grep -q '^16 ordinary forks: 11000 live inherited slots' "$d/musl.static"
flags=(--crate-type lib --edition 2024 -Cpanic=abort -Copt-level=3 -Crelocation-model=pic -Ccodegen-units=1 --emit obj -Dwarnings)
opts=(--crate-name velc_alloc "${flags[@]}" --cfg velc_allocator_fork_probe crates/velc-alloc/src/standalone.rs)
verus --compile "${opts[@]}" -o "$d/allocator.o";rustc "${opts[@]}" --extern "vstd=$VERUS_DIR/libvstd.rlib" -L "dependency=$VERUS_DIR" -o "$d/ordinary.o";cmp "$d/allocator.o" "$d/ordinary.o"
test -s "$core/allocator.o"
nm "$core/allocator.o" >"$d/production-names"
if grep -Eq '__test_(alloc_class_acquired|fork_class_blocked)' "$d/production-names";then exit 1;fi
"$cc" -O2 -std=c11 -Wall -Wextra -Werror -c tests/alloc-fork/interleave.c -o "$d/hook.o"
ld -static -z noexecstack "$core/crt1.o" "$d/hook.o" "$d/allocator.o" "$core/libvelc.a" -o "$d/probe";timeout 15 env -i "$d/probe" >"$d/probed";grep -q '^fork observed a held allocator lock' "$d/probed"
mkdir "$d/negative";cp crates/velc-alloc/src/*.rs "$d/negative/";sed -i 's/else{479-step}/else{478-step}/' "$d/negative/pool_logic.rs"
! cmp -s crates/velc-alloc/src/pool_logic.rs "$d/negative/pool_logic.rs"
if verus --compile --crate-name velc_alloc --crate-type lib --edition 2024 -Cpanic=abort --emit obj -o "$d/wrong.o" "$d/negative/standalone.rs" >"$d/wrong.log" 2>&1;then exit 1;fi
test ! -e "$d/wrong.o";grep -Eq 'postcondition not satisfied|possible arithmetic underflow|possible underflow' "$d/wrong.log"
echo 'PASS ordinary fork allocator: 16 mixed snapshots, all 11000 inherited slots, callbacks, real blocked lock interleaving, reverse-order mutation; static and same PIE'
