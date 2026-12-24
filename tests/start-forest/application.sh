#!/bin/bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT";core=$(realpath "${1:-target/velc}")
q=$(realpath "$VELC_REFS/sqlite-amalgamation-3500400");z=$(realpath "$VELC_REFS/zlib-1.3.1");export VELC_OUT="$core"
(cd "$q";printf '%s\n' 'e3f5d6901e7492af4a1fc8c4d745cae84c264942524c3fbfc02b82a5ca8818c8  sqlite3.c' 'abd1514e0351f79393d1be882830afdb40a8099e8257f311f0bfdf8486f11bea  sqlite3.h'|sha256sum -c --quiet)
bash tools/get-zlib.sh;cc="$MUSL_PREFIX/bin/musl-gcc";sdk="$ROOT/tools/velc-cc";d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT;cd "$d";mkdir away
"$sdk" --velc-dynamic -O2 -fPIC -I"$q" -c "$q/sqlite3.c" -o sqlite3.o
objs=();for u in adler32 crc32 deflate infback inffast inflate inftrees trees zutil compress uncompr gzclose gzlib gzread gzwrite;do
 "$sdk" --velc-dynamic -O2 -fPIC -D_GNU_SOURCE -D_LARGEFILE64_SOURCE=1 -DHAVE_UNISTD_H=1 -I"$z" -c "$z/$u.c" -o "$u.o";objs+=("$u.o");done
"$cc" -shared -Wl,-z,now,-z,relro,-soname,libfixture_sql.so sqlite3.o -o libfixture_sql.so
"$cc" -shared -Wl,-z,now,-z,relro,-soname,libfixture_z.so "${objs[@]}" -o libfixture_z.so
"$sdk" --velc-dynamic -std=c11 -O2 -Wall -Wextra -Werror -fPIC -I"$q" -I"$z" -c "$ROOT/tests/start-forest/application.c" -o app.o
for f in libfixture_{sql,z}.so;do test "$(readelf -Wd "$f"|sed -n 's/.*NEEDED.*\[\(.*\)\].*/\1/p'|xargs)" = libc.so;done
for first in sql z;do second=sql;[[ $first != sql ]]||second=z
 "$cc" -pie "-Wl,--dynamic-linker,$d/owner" '-Wl,-rpath,$ORIGIN' -Wl,-z,now,-z,relro app.o -L"$d" -Wl,--no-as-needed,-l:libfixture_$first.so,-l:libfixture_$second.so -o app
 test "$(readelf -Wd app|sed -n 's/.*NEEDED.*\[\(.*\)\].*/\1/p'|xargs)" = "libfixture_$first.so libfixture_$second.so libc.so"
 sha=$(sha256sum app libfixture_{sql,z}.so)
 for lib in "$MUSL_SO" "$core/libc.so";do owner=reference;[[ $lib != "$core/libc.so" ]]||owner=candidate
  ln -sfn "$lib" owner;(cd away;timeout 20 env -i LC_ALL=C "$d/app" "$d/libfixture_sql.so" "$d/libfixture_z.so") >"$owner.out" 2>"$owner.err"
  test ! -s "$owner.err";done
 cmp reference.out candidate.out;test "$sha" = "$(sha256sum app libfixture_{sql,z}.so)";grep -Fxq '3050004 1.3.1 48 c991cfc1' reference.out;cat reference.out
done
echo 'PASS stock SQLite and zlib as two real startup DSOs: both DT_NEEDED orders, same PIE, inode-checked implementations, 48 compressed database blobs and exact 393216 decoded bytes'
# The same real workload is now inside one DSO: the executable imports
# neither library directly, and both implementation owners must still match.
cat >driver.c <<'C'
extern int joined_work(int,char**);
int main(int argc,char **argv){return joined_work(argc,argv);}
C
"$sdk" --velc-dynamic -std=c11 -O2 -Wall -Wextra -Werror -fPIC -Dmain=joined_work -I"$q" -I"$z" -c "$ROOT/tests/start-forest/application.c" -o joined.o
"$sdk" --velc-dynamic -std=c11 -O2 -Wall -Wextra -Werror -fPIC -c driver.c -o driver.o
for first in sql z;do second=sql;[[ $first != sql ]]||second=z
 "$cc" -shared -Wl,--no-undefined,-z,now,-z,relro,-soname,libfixture_joined.so '-Wl,-rpath,$ORIGIN' joined.o -L"$d" -Wl,--no-as-needed,-l:libfixture_$first.so,-l:libfixture_$second.so -o libfixture_joined.so
 "$cc" -pie "-Wl,--dynamic-linker,$d/owner" '-Wl,-rpath,$ORIGIN' "-Wl,-rpath-link,$d" -Wl,-z,now,-z,relro driver.o -L"$d" -Wl,--no-as-needed,-l:libfixture_joined.so -o driver
 test "$(readelf -Wd driver|sed -n 's/.*NEEDED.*\[\(.*\)\].*/\1/p'|xargs)" = 'libfixture_joined.so libc.so'
 test "$(readelf -Wd libfixture_joined.so|sed -n 's/.*NEEDED.*\[\(.*\)\].*/\1/p'|xargs)" = "libfixture_$first.so libfixture_$second.so libc.so"
 sha=$(sha256sum driver libfixture_{joined,sql,z}.so)
 for lib in "$MUSL_SO" "$core/libc.so";do owner=reference;[[ $lib != "$core/libc.so" ]]||owner=candidate
  ln -sfn "$lib" owner;(cd away;timeout 20 env -i LC_ALL=C "$d/driver" "$d/libfixture_sql.so" "$d/libfixture_z.so") >"$owner.out" 2>"$owner.err"
  test ! -s "$owner.err";done
 cmp reference.out candidate.out;test "$sha" = "$(sha256sum driver libfixture_{joined,sql,z}.so)";grep -Fxq '3050004 1.3.1 48 c991cfc1' reference.out
done
echo 'PASS original SQLite/zlib as indirect sibling dependencies: real two-edge relay DSO in both link orders, same ELF inode identities and complete data roundtrip'
# This executable links only libc. The stock SQLite and zlib images must be
# discovered and relocated when an ordinary application opens the relay.
cat >runtime-driver.c <<'C'
#define _GNU_SOURCE
#include <dlfcn.h>
#include <stdio.h>
int main(int argc,char**argv){
 if(argc!=4)return 81;
 void*h=dlopen(argv[3],RTLD_NOW|RTLD_LOCAL);if(!h)return 82;
 int(*run)(int,char**)=(int(*)(int,char**))dlsym(h,"joined_work");
 if(!run || dlsym(RTLD_DEFAULT,"sqlite3_open") || dlsym(RTLD_DEFAULT,"compress2"))return 83;
 int rc=run(3,argv);if(dlclose(h))return 84;return rc;
}
C
"$sdk" --velc-dynamic -std=c11 -O2 -Wall -Wextra -Werror -fPIC -c runtime-driver.c -o runtime-driver.o
"$cc" -pie "-Wl,--dynamic-linker,$d/owner" -Wl,-z,now,-z,relro runtime-driver.o -o runtime-driver
test "$(readelf -Wd runtime-driver|sed -n 's/.*NEEDED.*\[\(.*\)\].*/\1/p'|xargs)" = libc.so
for first in sql z;do second=sql;[[ $first != sql ]] || second=z
 "$cc" -shared -Wl,--no-undefined,-z,now,-z,relro,-soname,libfixture_joined.so '-Wl,-rpath,$ORIGIN' joined.o -L"$d" -Wl,--no-as-needed,-l:libfixture_$first.so,-l:libfixture_$second.so -o libfixture_joined.so
 test "$(readelf -Wd libfixture_joined.so|sed -n 's/.*NEEDED.*\[\(.*\)\].*/\1/p'|xargs)" = "libfixture_$first.so libfixture_$second.so libc.so"
 sha=$(sha256sum runtime-driver libfixture_{joined,sql,z}.so)
 for lib in "$MUSL_SO" "$core/libc.so";do owner=reference;[[ $lib != "$core/libc.so" ]]||owner=candidate
  ln -sfn "$lib" owner;(cd away;timeout 20 env -i LC_ALL=C "$d/runtime-driver" "$d/libfixture_sql.so" "$d/libfixture_z.so" "$d/libfixture_joined.so") >"$owner.out" 2>"$owner.err";test ! -s "$owner.err";done
 cmp reference.out candidate.out;test "$sha" = "$(sha256sum runtime-driver libfixture_{joined,sql,z}.so)";grep -Fxq '3050004 1.3.1 48 c991cfc1' reference.out
done
echo 'PASS RTLD_LOCAL runtime SQLite/zlib: same unmodified stock SDK objects loaded behind a two-edge plugin, both dependency orders, 48 compressed database blobs with exact CRC and library owners'
