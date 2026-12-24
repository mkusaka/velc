#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"
core=$(realpath "${1:?built native core}")
d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
export VELC_OUT="$core"
cd "$d"
for shape in GOT COPY SINGLE_COPY;do
  flags=(-fPIC); [[ $shape == GOT ]] || flags=(-fPIE)
  [[ $shape != SINGLE_COPY ]] || flags+=(-DSINGLE)
  "${CC:-cc}" -nostdinc -isystem "$ROOT/abi/musl/include" -std=c11 -Wall -Wextra -Werror -O2 "${flags[@]}" -c "$ROOT/tests/env/environ-alias.c" -o "$shape.o"
  "$MUSL_PREFIX/bin/musl-gcc" -static "$shape.o" -o ref
  "$ROOT/tools/velc-cc" "$shape.o" -o native
  ld -pie -z noexecstack --dynamic-linker "$core/libc.so" -o pair "$core/Scrt1.o" "$shape.o" -L"$core" -lc
  readelf -rW pair >relocs
  if [[ $shape == GOT ]];then grep -Eq 'GLOB_DAT +[[:xdigit:]]+ ___environ( |$)' relocs;else grep -E 'COPY .*environ( |$)' relocs >/dev/null;fi
  for i in ref native;do env -i VELC_ENV_ALIAS=owned "./$i" >"$i.out";done
  env -i VELC_ENV_ALIAS=owned ./pair >own.out
  env -i VELC_ENV_ALIAS=owned "$MUSL_SO" ./pair >pinned.out
  cmp ref.out native.out;cmp pinned.out own.out
  grep -q '^initial 1$' ref.out
  if [[ $shape == GOT ]];then grep -q '^cells 1 1 1$' ref.out;cmp ref.out own.out;fi
done
for f in "$MUSL_SO" "$core/libc.so";do
  readelf -W --dyn-syms "$f" | awk '$4=="OBJECT"&&$6=="DEFAULT"&&$3==8 {
    if($8=="__environ"&&$5=="GLOBAL") a=$2;
    if(($8=="environ"||$8=="_environ"||$8=="___environ")&&$5=="WEAK") b[$8]=$2
  } END {exit a==""||length(b)!=3||a!=b["environ"]||a!=b["_environ"]||a!=b["___environ"]}'
done
echo 'PASS four environment data symbols: one native strong + three weak ELF aliases; GOT/COPY paired observations'
