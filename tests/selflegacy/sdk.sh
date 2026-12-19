#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"; cd "$ROOT"
d=$(mktemp -d); trap 'rm -rf -- "$d"' EXIT
for lang in c c++; do
 cc=cc; std=c11; [[ $lang = c ]] || { cc=c++; std=c++17; }
 for mode in GNU BSD XOPEN POSIX; do
   case "$mode" in
     GNU) flag=_GNU_SOURCE ;;
     BSD) flag=_BSD_SOURCE ;;
     XOPEN) flag=_XOPEN_SOURCE=700 ;;
     POSIX) flag=_POSIX_C_SOURCE=200809L ;;
   esac
   for sym in setpgrp brk sbrk; do
     case "$sym" in
       setpgrp) decl='pid_t (*p)(void)=setpgrp;' ;;
       brk) decl='int (*p)(void*)=brk;' ;;
       sbrk) decl='void *(*p)(intptr_t)=sbrk;' ;;
     esac
     printf '#include <unistd.h>\n#include <stdint.h>\n%s\n' "$decl" > "$d/src"
     for arm in musl velc; do
       inc="$MUSL_PREFIX/include"; [[ $arm = musl ]] || inc=abi/musl/include
       if "$cc" -U_GNU_SOURCE -D"$flag" -x "$lang" -std="$std" -nostdinc -Wall -Wextra -Werror -isystem "$inc" -c "$d/src" -o "$d/$arm.o" > "$d/$arm.log" 2>&1; then
         [[ $mode = GNU || $mode = BSD || ( $mode = XOPEN && $sym = setpgrp ) ]]
       else
         [[ $mode = POSIX || ( $mode = XOPEN && $sym != setpgrp ) ]] || { cat "$d/$arm.log"; exit 1; }
         grep -F "$sym" "$d/$arm.log" >/dev/null
       fi
     done
   done
 done
done
echo 'PASS pinned C11/C++17 exact declaration signatures and feature visibility'
