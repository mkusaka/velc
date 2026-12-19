#!/bin/bash
set -euo pipefail;source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT";core=$(realpath "${1:-target/velc}");d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
cc="$MUSL_PREFIX/bin/musl-gcc"; extra_owner=${2:-}; profiles=(musl velc);if [[ -n $extra_owner ]];then extra_owner=$(realpath "$extra_owner");profiles+=(elf-local);fi
for hash in sysv gnu both;do
 p="$d/$hash";mkdir -p "$p/away"
 "$cc" -fPIC -shared -O2 -Wall -Wextra -Werror -Wl,-soname,pf.so,-z,now,-z,relro,--hash-style,"$hash" tests/protected-functions/leaf.c -o "$p/pf.so"
 readelf --dyn-syms -W "$p/pf.so">"$p/sym"
 readelf -rW "$p/pf.so"|awk '/R_X86_64_64 .*velc_pf_collision/{hit=1} END{exit !hit}'
 awk '$4=="FUNC"&&$5=="GLOBAL"&&$6=="PROTECTED"&&$8=="velc_pf_external"{s=1}$4=="FUNC"&&$5=="WEAK"&&$6=="PROTECTED"&&$8=="velc_pf_weak"{w=1}END{exit !(s&&w)}' "$p/sym"
 for route in startup dlopen;do extra=();if [[ $route == startup ]];then extra=(-DSTARTUP '-Wl,-rpath,$ORIGIN' -L"$p" -Wl,--no-as-needed,-l:pf.so);fi
 "$cc" -O2 -fPIC -pie -Wall -Wextra -Werror tests/protected-functions/app.c -Wl,-E,-z,relro,-z,now,--dynamic-linker,"$p/owner" "${extra[@]}" -o "$p/$route"
 if [[ $route == startup ]];then readelf -rW "$p/$route" | awk '/(JUMP_SLOT|GLOB_DAT).*velc_pf_external/{s=1}/(JUMP_SLOT|GLOB_DAT).*velc_pf_weak/{w=1}END{exit !(s&&w)}';fi
 initial=$(sha256sum "$p/pf.so" "$p/$route")
 for side in "${profiles[@]}";do so="$MUSL_SO";mode=pinned;[[ $side == musl ]]||so="$core/libc.so";if [[ $side == elf-local ]];then so="$extra_owner";mode=gabi;fi;ln -sfn "$(realpath "$so")" "$p/owner"
 (cd "$p/away";env -i LC_ALL=C timeout -k 1 8 "$p/$route" "$p/pf.so" "$mode") >"$p/$side-$route.out" 2>"$p/$side-$route.err" || { rc=$?;cat "$p/$side-$route.err" >&2;echo "$hash $route $side exit $rc" >&2;exit 1; }
 test ! -s "$p/$side-$route.err";cmp "$p/musl-$route.out" "$p/$side-$route.out"
 done
 test "$initial" = "$(sha256sum "$p/pf.so" "$p/$route")"
 done
done
echo 'PASS protected function definitions: same startup/loaded DSOs, strong/weak owners, default interposition and hidden isolation across three ELF hash profiles'
