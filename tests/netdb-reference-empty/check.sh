#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT"
core=$(realpath "$1");m="$MUSL_PREFIX/lib";d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
cc -nostdinc -isystem abi/musl/include -std=c11 -fno-builtin -fPIE -O2 -Wall -Wextra -Werror -c tests/netdb-reference-empty/fixture.c -o "$d/app.o"
ld -static -z noexecstack "$m/crt1.o" "$d/app.o" "$m/libc.a" -o "$d/ref"
ld -static -z noexecstack "$core/crt1.o" "$d/app.o" "$core/libvelc.a" -o "$d/native"
ld -pie -z noexecstack --dynamic-linker "$core/libc.so" "$core/Scrt1.o" "$d/app.o" -L"$core" -lc -o "$d/pie"
[[ $(readelf -dW "$d/pie"|awk '$2=="(NEEDED)"{print $NF}') = '[libc.so]' ]]
"$d/ref" >"$d/r";"$d/native" >"$d/a";"$d/pie" >"$d/b";"$m/libc.so" "$d/pie" >"$d/c"
for s in a b c;do cmp "$d/r" "$d/$s";done;cat "$d/r"
echo 'PASS eleven reference-empty legacy database names: no runtime lookup or enumeration claimed'
(cd "$VELC_REFS/musl-1.2.6" && sha256sum -c --quiet "$ROOT/tests/netdb-reference-empty/pinned-source.sha256")
for lang in c c++;do cc=cc;std=c11;[[ $lang = c ]]||{ cc=c++;std=c++17;};for feature in _GNU_SOURCE _POSIX_C_SOURCE=200809L;do
 for provider in ref owner;do h="$MUSL_PREFIX/include";[[ $provider = ref ]]||h="$ROOT/abi/musl/include"
 "$cc" -x "$lang" -std="$std" -D"$feature" -Wall -Wextra -Werror -nostdinc -ffreestanding -isystem "$h" -c "$ROOT/tests/netdb-reference-empty/sdk.c" -o "$d/sdk-$provider.o";done;cmp "$d/sdk-ref.o" "$d/sdk-owner.o"
done;done
python3 "$ROOT/tests/netdb-reference-empty/image.py" "$m/libc.so" "$core/libc.so" "$d/ref" "$d/native"
