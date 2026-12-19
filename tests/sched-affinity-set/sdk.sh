#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT"
d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
printf '#include <sched.h>\nint (*aff_ptr)(pid_t,size_t,const cpu_set_t*)=sched_setaffinity;\n' > "$d/sdk"
for lang in c c++; do
  cc=cc; std=c11; [[ $lang = c ]]||{ cc=c++; std=c++17; }
  for h in "$MUSL_PREFIX/include" abi/musl/include; do
    args=(-x "$lang" -std="$std" -nostdinc -isystem "$h" -Wall -Wextra -Werror -c "$d/sdk" -o "$d/o")
    "$cc" -U_GNU_SOURCE -D_GNU_SOURCE "${args[@]}"
    if "$cc" -U_GNU_SOURCE -D_POSIX_C_SOURCE=200809L "${args[@]}" >"$d/log" 2>&1; then exit 1; fi
    grep -F sched_setaffinity "$d/log" >/dev/null
  done
done
