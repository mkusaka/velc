#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"
core=$(realpath "${1:-$ROOT/target/velc}")
out=$(mktemp -d); trap 'rm -rf -- "$out"' EXIT
export VELC_OUT="$core"
sdk="$ROOT/tools/velc-cc"
cd "$out"
bash "$sdk" --velc-dynamic -std=c11 -O2 -Wall -Wextra -Werror -c "$ROOT/tests/cookie/exit.c" -o pair.o
"$MUSL_PREFIX/bin/musl-gcc" -static -no-pie pair.o -o ref
bash "$sdk" pair.o -o own
bash "$sdk" --velc-dynamic pair.o -o dyn
for mode in s e p f z o c; do
    for owner in ref own dyn; do timeout 5 env -i LC_ALL=C "./$owner" "$mode" >"$owner.out"; done
    timeout 5 env -i LC_ALL=C "$MUSL_SO" ./dyn "$mode" >hosted.out
    cmp ref.out hosted.out
    cmp own.out dyn.out
    case $mode in
        s|z) expected='AWZR 1' ;;
        p|f) expected='AWR 1' ;;
        e) expected='AR 1' ;;
        o|c)
            # Existing ordinary flush/close policy deliberately unchanged.
            printf 'WZAR 1\n' | cmp - ref.out
            printf 'WAR 1\n' | cmp - own.out
            continue ;;
    esac
    printf '%s\n' "$expected" | cmp - ref.out
    cmp ref.out own.out
done
sha256sum pair.o
echo 'PASS terminal cookie dispatch: complete/empty/short/payload-error/tail-error, offset and order; normal flush/close unchanged'
