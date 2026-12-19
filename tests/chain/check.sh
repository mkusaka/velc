#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"
candidate=$(realpath "${1:-target/velc}/libc.so")
fixture=$ROOT/tests/chain
mkdir -p "$ROOT/target/tests"
out=$(mktemp -d "$ROOT/target/tests/chain.XXXXXX")
cc=$MUSL_PREFIX/bin/musl-gcc
common=(-fPIC -fno-builtin -O2 -Wall -Wextra -Werror)
mkdir "$out/components"
cd "$out"
"$cc" "${common[@]}" -shared -Wl,-soname,chain-leaf.so,-z,now,-z,text \
    "$fixture/leaf.c" -o components/chain-leaf.so
"$cc" "${common[@]}" -shared -Wl,-soname,chain-outer.so,-z,now,-z,text,-rpath,'$ORIGIN' \
    "$fixture/outer.c" -L"$out/components" -Wl,-l:chain-leaf.so -o components/chain-outer.so
# A failed binding must not leave a mapped leaf or run its constructor.
"$cc" "${common[@]}" -DCHAIN_MISSING_IMPORT -shared     -Wl,-soname,chain-bad.so,-z,now,-z,text,-rpath,'$ORIGIN',--no-as-needed     "$fixture/outer.c" -L"$out/components" -Wl,-l:chain-leaf.so -o components/chain-bad.so
"$cc" "${common[@]}" -shared -Wl,-soname,chain-extra.so,-z,now,-z,text,-rpath,'$ORIGIN:./unused'     "$fixture/outer.c" -L"$out/components" -Wl,-l:chain-leaf.so -o components/chain-extra.so
"$cc" "${common[@]}" -fPIE -pie -Wl,--export-dynamic,--dynamic-linker,"$out/chosen" "$fixture/app.c" -o program
test "$(readelf -dW program | sed -n 's/.*(NEEDED).*\[\([^]]*\)\].*/\1/p')" = libc.so
readelf -dW components/chain-outer.so > dependencies.txt
grep -Fq '[chain-leaf.so]' dependencies.txt
grep -Fq '[$ORIGIN]' dependencies.txt
sha256sum program components/*.so > inputs.sha256
for side in musl velc; do
    target=$MUSL_SO
    if [[ $side == velc ]]; then target=$candidate; fi
    ln -sfn "$target" chosen
    rc=0
    args=("$out/components/chain-outer.so" "$out/components/chain-leaf.so"
          "$out/components/leaf-hold" "$out/components/chain-bad.so")
    if [[ $side == velc ]]; then args+=("$out/components/chain-extra.so"); fi
    env -i LC_ALL=C /usr/bin/timeout 8 ./program "${args[@]}" >"$side.out" 2>"$side.err" || rc=$?
    echo "$side dependency fixture status $rc"
    printf '%s\n' "$rc" >"$side.status"
    rc=0
    env -i LC_ALL=C VELC_PRELOAD_MODE=yes /usr/bin/timeout 8 ./program "${args[@]}" >"$side.preloaded.out" 2>"$side.preloaded.err" || rc=$?
    test "$rc" = 0
    cmp "$side.out" "$side.preloaded.out"
    cmp "$side.err" "$side.preloaded.err"
done
sha256sum -c --quiet inputs.sha256
test "$(cat musl.status)" = 0
test "$(cat velc.status)" = 0
cmp musl.out velc.out
cmp musl.err velc.err
printf '%s\n' 'dependency order, handle scope, rollback and promotion matched' 'outer fini' 'leaf fini' | cmp - velc.out

echo "PASS native sibling dependency: same ELF/providers, rollbacks, scoping and exact-origin profile"
