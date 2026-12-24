#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"; cd "$ROOT"
core=$(realpath "${1:?core}")
reference="$MUSL_PREFIX/lib"
printf 'c9fec8b16716f16a11c2e757edbc0cfd1ee5bbd132141f68d2f960781662627d  %s\n' "$reference/libc.a" | sha256sum -c --quiet
out=$(mktemp -d); trap 'rm -rf -- "$out"' EXIT
for kind in md5 sha256 sha512; do
    file="tests/crypt-legacy/$kind.c"
    if [[ $kind == md5 ]]; then file=tests/s92r-cryptmd5/cases.c; fi
    symbol="__crypt_$kind"
    cc -std=c11 -nostdinc -isystem abi/musl/include -O2 -Wall -Wextra -Werror -fno-pie -fno-builtin -fno-stack-protector \
        -c "$file" -o "$out/$kind.o"
    ld -static -z noexecstack -Map="$out/$kind.ref.map" -o "$out/$kind.ref" "$reference/crt1.o" "$out/$kind.o" "$reference/libc.a"
    ld -static -z noexecstack -Map="$out/$kind.own.map" -o "$out/$kind.own" "$core/crt1.o" "$out/$kind.o" "$core/libvelc.a"
    grep -F "libc.a(crypt_$kind.lo)" "$out/$kind.ref.map" >/dev/null
    grep -F "libvelc.a(crypt$kind.o)" "$out/$kind.own.map" >/dev/null
    for mode in ref own; do
        test -z "$(nm -u "$out/$kind.$mode")"
        if readelf -lW "$out/$kind.$mode" | grep -E 'INTERP|DYNAMIC' >/dev/null; then exit 1; fi
        timeout 15 env -i LC_ALL=C "$out/$kind.$mode" >"$out/$kind.$mode.out" 2>"$out/$kind.$mode.err"
        test ! -s "$out/$kind.$mode.err"
    done
    cmp "$out/$kind.ref.out" "$out/$kind.own.out"
    case "$kind" in
        md5) n=1563; hash=b4cf8a9b419a37a5cd1f7e8c50ed77560d2ab9a8f95e14d98ea36144e9fea16b ;;
        sha256) n=78; hash=04ce614e971366f4429d7fcd80df3cd5fb5870f03caa81320958b0c735878c56 ;;
        sha512) n=84; hash=e070b9e027f37f1e4ab6a3c2dbb6c6f1fd22ddb9a4f61154985b4535356824f2 ;;
    esac
    test "$(wc -l <"$out/$kind.own.out")" -eq "$n"
    test "$(sha256sum "$out/$kind.own.out" | cut -d' ' -f1)" = "$hash"
    printf 'PASS %s: %s native static same-C observations; matched output SHA %s\n' "$symbol" "$n" "$hash"
done
# Guard against leaked Rust implementation methods, not only C names.
if readelf --wide --dyn-syms "$core/libc.so" | awk '$7!="UND" && $8 ~ /velc_crypt(md5|sha256|sha512)/ {bad=1} END{exit !bad}'; then
    echo "unexpected public Rust crypt implementation symbol" >&2
    exit 1
fi
python3 tests/sdk/s92-elf-only.py "$reference/libc.a" "$MUSL_SO" "$core/libvelc.a" "$core/libc.so"
