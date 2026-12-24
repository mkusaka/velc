#!/usr/bin/env bash
set -euo pipefail
here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd);source "$here/../../tools/env.sh";cd "$ROOT"
core=$(realpath "${1:-target/velc}");m="$MUSL_PREFIX/lib";t=$(mktemp -d);trap 'rm -rf -- "$t"' EXIT
(cd "$MUSL_SRC";sha256sum -c --quiet "$here/pinned.sha256")
cc -std=c11 -O2 -Wall -Wextra -Werror -fno-builtin -nostdinc -isystem abi/musl/include -fPIE -c "$here/fixture.c" -o "$t/in.o"
for lang in c c++;do compiler=cc;std=c11;[[ $lang = c ]]||{ compiler=c++;std=c++17;};for feature in _POSIX_C_SOURCE=200809L _GNU_SOURCE;do
 for owner in ref impl;do h="$MUSL_PREFIX/include";[[ $owner == ref ]]||h="$PWD/abi/musl/include";"$compiler" -D"$feature" -x "$lang" -std="$std" -Werror -Wall -Wextra -ffreestanding -nostdinc -isystem "$h" -c "$here/sdk.c" -o "$t/sdk-$owner.o";done;cmp "$t/sdk-ref.o" "$t/sdk-impl.o"
done;done
ld -static -z noexecstack "$m/crt1.o" "$t/in.o" "$m/libc.a" -o "$t/ref"
ld -static -z noexecstack "$core/crt1.o" "$t/in.o" "$core/libvelc.a" -o "$t/impl"
"$MUSL_PREFIX/bin/musl-gcc" -pie "-Wl,--dynamic-linker,$core/libc.so" "$t/in.o" -o "$t/pie";test "$(readelf -dW "$t/pie"|grep -c '(NEEDED).*\[libc.so\]')" = 1
for so in "$m/libc.so" "$core/libc.so" "$t/impl" "$t/ref";do
 readelf -Ws "$so" | awk '$NF~/^sched_(getparam|setparam|getscheduler|setscheduler)$/ && $7!="UND" {if($4!="FUNC"||$5!="GLOBAL"||$6!="DEFAULT")bad=1;addr[$2]=1;seen[$NF]=1} END{exit (bad||length(addr)!=4||length(seen)!=4)}'
done
"$t/ref" >"$t/r";"$t/impl" >"$t/a";"$t/pie" >"$t/b";"$m/libc.so" "$t/pie" >"$t/c";for a in a b c;do cmp "$t/r" "$t/$a";done
grep -Fx '96 pinned ENOSYS dispositions; native scheduler syscalls prohibited' "$t/r"
