#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"
core=$(realpath "${1:-target/velc}")
mkdir -p "$ROOT/target/tests"
tmp=$(mktemp -d "$ROOT/target/tests/pow-strict.XXXXXXXX");trap 'rm -rf -- "$tmp"' EXIT
cc=$MUSL_PREFIX/bin/musl-gcc
run_case(){ local want=$1; shift; local st=0; env -i LC_ALL=C timeout 45 "$@" >"$tmp/raw" || st=$?; test "$st" = 54;test "$(wc -c < "$tmp/raw")" = 29120000; echo "$want  $tmp/raw" |sha256sum -c --quiet; }
expected=89409b76900d71bf6d63189e9c035d7e3cba0da92786b2e587a86a22aeb1a3e5
"$cc" -std=c11 -O2 -fno-builtin -fno-pie -c tests/pow/strict.c -o "$tmp/probe.o"
"$cc" -static -no-pie "$tmp/probe.o" -lm -o "$tmp/ref"
ld -static -z noexecstack -Map="$tmp/map" -o "$tmp/owned" "$core/crt1.o" "$tmp/probe.o" "$core/libvelc.a"
grep -Fq 'libvelc.a(velc_c-pow.o)' "$tmp/map";test -z "$(nm -u "$tmp/owned")"
run_case "$expected" "$tmp/ref";run_case "$expected" "$tmp/owned"
"$cc" -std=c11 -O2 -fno-builtin -fPIC -DDYNAMIC -c tests/pow/strict.c -o "$tmp/lookup.o"
"$cc" -pie "-Wl,--dynamic-linker,$tmp/chosen" "$tmp/lookup.o" -lm -o "$tmp/pie"
for src in "$MUSL_SO" "$core/libc.so";do ln -sfn "$src" "$tmp/chosen";run_case "$expected" "$tmp/pie" "$src";done
echo 'PASS optimized pow: 520000 native states exact on static and same-PIE interpreter pairs'
