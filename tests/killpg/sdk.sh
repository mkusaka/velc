#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT"
d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
printf '#include <signal.h>\nint (*k)(pid_t,int)=killpg;\n' > "$d/sdk"
for lang in c c++;do
 cc=cc;std=c11; [[ $lang = c ]] || { cc=c++;std=c++17; }
 for h in "$MUSL_PREFIX/include" abi/musl/include;do
  a=(-x "$lang" -std="$std" -U_GNU_SOURCE -nostdinc -isystem "$h" -Wall -Wextra -Werror -c "$d/sdk" -o "$d/o")
  for flag in _GNU_SOURCE _BSD_SOURCE _XOPEN_SOURCE=700;do "$cc" "${a[@]}" -D"$flag";done
  if "$cc" "${a[@]}" -D_POSIX_C_SOURCE=200809L >"$d/err" 2>&1;then exit 1;fi
  grep -F killpg "$d/err" >/dev/null
 done
done
