#!/usr/bin/env bash
# Normal, compiler-generated ELF only: no hand-written or mutated ELF metadata.
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"; cd "$ROOT"
core=$(realpath "${1:-target/velc}");cc="$MUSL_PREFIX/bin/musl-gcc"
w=$(mktemp -d);trap 'rm -rf -- "$w"' EXIT
mkdir "$w/away"
cat >"$w/app.c" <<'C'
#include <stdio.h>
int fixture_indexed_hit(void);
int fixture_following(void);
int fixture_indexed_weak(void);
int fixture_app_precedence(void) { return 12; }
int main(void)
{
    int a=fixture_indexed_hit();
    int b=fixture_following();
    int c=fixture_indexed_weak();
    if (a!=42 || b!=17 || c!=23) return 2;
    printf("%d/%d/%d\n",a,b,c);
    return 0;
}
C
cat >"$w/follow.c" <<'C'
int fixture_following(void){ return 17; }
C
"$cc" -O2 -Wall -Wextra -Werror -fPIE -c "$w/app.c" -o "$w/app.o"
sha256sum "$w/app.o" >"$w/app-object.sha"
for shape in small indexed budget-fallback;do
python3 - "$shape" >"$w/bulk.c" <<'PY'
import sys
shape=sys.argv[1]
print("int fixture_app_precedence(void);")
print("int fixture_indexed_hit(void) { return 30+fixture_app_precedence(); }")
print("__attribute__((weak)) int fixture_indexed_weak(void) { return 23; }")
suffix=('X'*560) if shape=='budget-fallback' else ''
for i in range(151 if shape!='small' else 5):
    print(f'int fixture_bulk_{i:03d}{suffix}(void) {{ return {i}; }}')
PY
for style in gnu both;do
 shared=(-O2 -fPIC -shared "-Wl,--hash-style=$style,-z,now,-z,relro")
 "$cc" "${shared[@]}" -Wl,-soname,libbulk.so "$w/bulk.c" -o "$w/libbulk.so"
 "$cc" "${shared[@]}" -Wl,-soname,libfollowing.so "$w/follow.c" -o "$w/libfollowing.so"
 "$cc" -pie -Wl,--export-dynamic,-z,now,-z,relro,"--dynamic-linker,$w/provider" '-Wl,-rpath,$ORIGIN' \
  "$w/app.o" -L"$w" -Wl,--no-as-needed,-l:libbulk.so,-l:libfollowing.so -o "$w/app"
 readelf -dW "$w/libbulk.so" >"$w/bulk.dynamic"
 readelf --dyn-syms -W "$w/libbulk.so" >"$w/bulk.symbols"
 readelf -rW "$w/app" >"$w/app.relocs"
 for sym in fixture_indexed_hit fixture_indexed_weak fixture_following;do grep -Eq "R_X86_64_JUMP_SLOT .* $sym [+] 0$" "$w/app.relocs";done
 grep -Eq 'FUNC +WEAK +DEFAULT +[0-9]+ +fixture_indexed_weak$' "$w/bulk.symbols"
 count=$(awk '/contains [0-9]+ entries:/{print $(NF-1)}' "$w/bulk.symbols")
 bytes=$(awk '/\(STRSZ\)/{print $(NF-1)}' "$w/bulk.dynamic")
 case "$shape" in
 small) test "$count" -lt 128 ;;
 indexed) test "$count" -ge 128;test "$count" -le 4096;test "$bytes" -le 65536 ;;
 budget-fallback) test "$count" -ge 128;test "$count" -le 4096;test "$bytes" -gt 65536 ;;
 esac
 sha256sum "$w/app" "$w/libbulk.so" "$w/libfollowing.so" >"$w/unchanged"
 for lib in "$MUSL_SO" "$core/libc.so";do
  ln -sfn "$(realpath "$lib")" "$w/provider"
  (cd "$w/away";timeout 15 env -i LC_ALL=C "$w/app") >"$w/out" 2>"$w/err"
  grep -xFq '42/17/23' "$w/out";test "$(wc -l <"$w/out")" = 1;test ! -s "$w/err"
  sha256sum -c --quiet "$w/unchanged"
 done
 printf 'PASS owned startup filter: %s/%s count=%s dynstr=%s, strong hit/following DSO/weak owner/app precedence exact\n' "$shape" "$style" "$count" "$bytes"
done
done
sha256sum -c --quiet "$w/app-object.sha"
