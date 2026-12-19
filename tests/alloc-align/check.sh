#!/bin/bash
set -euo pipefail;source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT";core=$(realpath "${1:-target/velc}");d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
cc="$MUSL_PREFIX/bin/musl-gcc";tools/velc-cc --velc-dynamic -O2 -Wall -Wextra -Werror -c tests/alloc-align/pair.c -o "$d/app.o"
"$cc" -static -no-pie "$d/app.o" -o "$d/musl"
ld -static -z noexecstack -Map="$d/map" "$core/crt1.o" "$d/app.o" "$core/libvelc.a" -o "$d/velc"
grep -Fq 'libvelc.a(allocator.o)' "$d/map";test -z "$(nm -u "$d/velc")"
"$cc" -pie "-Wl,--dynamic-linker,$d/provider" "$d/app.o" -o "$d/pair"
test "$(readelf -dW "$d/pair"|sed -n 's/.*NEEDED.*\[\(.*\)\].*/\1/p')" = libc.so
for a in musl velc;do for m in static dynamic;do
 exe="$d/$a";if [[ $m = dynamic ]];then so="$MUSL_SO";[[ $a = musl ]]||so="$core/libc.so";ln -sfn "$(realpath "$so")" "$d/provider";exe="$d/pair";fi
 timeout 45 env -i LC_ALL=C "$exe" >"$d/$a.$m" 2>"$d/$a.$m.err";test ! -s "$d/$a.$m.err";cmp "$d/musl.static" "$d/$a.$m"
done;done
grep -Eq '^15551 [0-9a-f]{16}$' "$d/musl.static"
for h in malloc.h stdlib.h;do
 printf '#include <%s>\nvoid *(*a)(size_t,size_t)=memalign; void *(*v)(size_t)=valloc;\n' "$h" >"$d/visible.c"
 for lang in c c++;do st=c11;[[ $lang = c ]]||st=c++17;cc -nostdinc -Iabi/musl/include -D_GNU_SOURCE -std="$st" -x "$lang" -Wall -Wextra -Werror -c "$d/visible.c" -o "$d/visible.o";done
 if [[ $h = stdlib.h ]]; then if cc -nostdinc -Iabi/musl/include -std=c11 -Werror -c "$d/visible.c" -o "$d/strict.o" >"$d/reject" 2>&1;then exit 1;fi;grep -q 'undeclared' "$d/reject";fi
done
mkdir "$d/wrong";cp crates/velc-alloc/src/*.rs "$d/wrong/";sed -i 's/n>=limit-slack {Err(12)}/n>limit-slack {Err(12)}/' "$d/wrong/plan.rs";! cmp -s "$d/wrong/plan.rs" crates/velc-alloc/src/plan.rs
if verus --compile --crate-name velc_alloc --crate-type lib --edition 2024 -Cpanic=abort --emit obj -o "$d/wrong.o" "$d/wrong/standalone.rs" >"$d/wrong.log" 2>&1;then exit 1;fi
test ! -e "$d/wrong.o";grep -q 'postcondition not satisfied' "$d/wrong.log"
echo "PASS allocator native alignment: $(cat "$d/musl.static"); same application object, static/owned PIE, GNU C/C++ and size-limit mutation"
