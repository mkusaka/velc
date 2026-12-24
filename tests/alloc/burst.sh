#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT"
core=$(realpath "${1:-target/velc}");cc="$MUSL_PREFIX/bin/musl-gcc"
d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
tools/velc-cc --velc-dynamic -std=c11 -O2 -Wall -Wextra -Werror -c tests/alloc/burst.c -o "$d/app.o"
"$cc" -static -no-pie "$d/app.o" -o "$d/musl"
ld -static -z noexecstack -Map="$d/map" "$core/crt1.o" "$d/app.o" "$core/libvelc.a" -o "$d/velc"
grep -Fq 'libvelc.a(allocator.o)' "$d/map";test -z "$(nm -u "$d/velc")"
"$cc" -pie "-Wl,--dynamic-linker,$d/provider" "$d/app.o" -o "$d/pair"
test "$(readelf -dW "$d/pair"|sed -n 's/.*NEEDED.*\[\(.*\)\].*/\1/p')" = libc.so
for a in musl velc;do so="$MUSL_SO";if [[ $a = velc ]];then so="$core/libc.so";fi;ln -sfn "$(realpath "$so")" "$d/provider"
 for mode in static dynamic;do exe="$d/$a";if [[ $mode == dynamic ]];then exe="$d/pair";fi
  timeout 90 env -i LC_ALL=C "$exe" >"$d/$a.$mode";cmp "$d/musl.static" "$d/$a.$mode"
 done;done

grep -Fxq '120000 guarded burst lifetimes; 76800 cross-thread frees; constrained child ENOMEM and reuse' "$d/musl.static"
echo "PASS native allocator burst: 120000 guarded lifetimes/76800 thread-to-thread frees/real child ENOMEM and recovery; static and same PIE exact"
for kind in ring idle;do
 mkdir "$d/$kind";cp crates/velc-alloc/src/*.rs "$d/$kind/"
 if [[ $kind = ring ]];then sed -i 's/{x-count}/{x-count+1}/' "$d/$kind/pool_logic.rs"
 else sed -i 's/self.recycled!=self.issued {return false;}/self.recycled==self.issued {return false;}/' "$d/$kind/pool_logic.rs";fi
 if cmp -s "$d/$kind/pool_logic.rs" crates/velc-alloc/src/pool_logic.rs;then echo "stale allocator $kind mutation" >&2;exit 1;fi
 if verus --compile --crate-name velc_alloc --crate-type lib --edition 2024 -Cpanic=abort --emit obj -o "$d/$kind.o" "$d/$kind/standalone.rs" >"$d/$kind.log" 2>&1;then exit 1;fi
 test ! -e "$d/$kind.o";grep -Fq 'postcondition not satisfied' "$d/$kind.log"
done
echo "PASS allocator ring/reclamation mutations rejected by verifier before object"
