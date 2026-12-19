#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT"
d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
printf '%s\n' '#include <sys/mman.h>' 'int (*p)(int)=mlockall;' 'int (*q)(void)=munlockall;' 'int flags[]={MCL_CURRENT,MCL_FUTURE,MCL_ONFAULT};' >"$d/sdk"
for lang in c c++;do
 cc=cc;std=c11; [[ $lang = c ]]||{ cc=c++;std=c++17; }
 for flag in _GNU_SOURCE _XOPEN_SOURCE=700 _POSIX_C_SOURCE=200809L;do
  "$cc" -x "$lang" -std="$std" -U_GNU_SOURCE -D"$flag" -nostdinc -Wall -Wextra -Werror -isystem "$MUSL_PREFIX/include" -c "$d/sdk" -o "$d/ref.o"
  "$cc" -x "$lang" -std="$std" -U_GNU_SOURCE -D"$flag" -nostdinc -Wall -Wextra -Werror -isystem abi/musl/include -c "$d/sdk" -o "$d/own.o"
  cmp "$d/ref.o" "$d/own.o"
 done
done
