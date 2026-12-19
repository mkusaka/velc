#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT"
d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
printf '%s\n' '#include <shadow.h>' 'int (*a)(void)=lckpwdf,*unused;' 'int (*b)(void)=ulckpwdf;' 'void (*c)(void)=setspent;' 'void (*e)(void)=endspent;' 'struct spwd *(*f)(void)=getspent;' > "$d/shadow"
printf '%s\n' '#include <unistd.h>' 'long (*a)(void)=gethostid;' > "$d/id"
for lang in c c++; do
 cc=cc; std=c11; [[ $lang = c ]] || { cc=c++;std=c++17; }
 for h in "$MUSL_PREFIX/include" abi/musl/include; do
  flags=(-x "$lang" -std="$std" -U_GNU_SOURCE -nostdinc -isystem "$h" -Wall -Wextra -Werror -c -o "$d/o")
  for macro in _GNU_SOURCE _BSD_SOURCE _XOPEN_SOURCE=700 _POSIX_C_SOURCE=200809L; do
   "$cc" "${flags[@]}" -D"$macro" "$d/shadow"
   if [[ $macro = _POSIX* ]];then
    if "$cc" "${flags[@]}" -D"$macro" "$d/id" >"$d/log" 2>&1;then exit 1;fi
    grep -w gethostid "$d/log" >/dev/null
   else
    "$cc" "${flags[@]}" -D"$macro" "$d/id"
   fi
  done
 done
done
