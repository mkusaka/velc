#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"
t=$(mktemp -d); trap 'rm -rf -- "$t"' EXIT
cat >"$t/decl" <<'EOF'
#include <netdb.h>
typedef int (*v4_type)(const char *, struct hostent *, char *, size_t, struct hostent **, int *);
typedef int (*explicit_type)(const char *, int, struct hostent *, char *, size_t, struct hostent **, int *);
v4_type v4 = &gethostbyname_r;
explicit_type vAny = &gethostbyname2_r;
EOF
for inc in "$ROOT/abi/musl/include" "$MUSL_PREFIX/include";do
 for lang in c c++;do
  case "$lang" in c) standard=c11; compiler=cc;; c++) standard=c++17; compiler=c++;; esac
  for feature in _GNU_SOURCE _BSD_SOURCE _POSIX_C_SOURCE=200809L;do
   opts=(-x "$lang" "-std=$standard" -nostdinc -isystem "$inc" -U_GNU_SOURCE "-D$feature" -Wall -Wextra -Werror -fsyntax-only "$t/decl")
   if [[ $feature == _POSIX* ]];then
    if "$compiler" "${opts[@]}" >"$t/log" 2>&1;then exit 1;fi
    grep -Eq 'error:.*gethostbyname_r.*(undeclared|not declared)' "$t/log"
    grep -Eq 'error:.*gethostbyname2_r.*(undeclared|not declared)' "$t/log"
   else
    "$compiler" "${opts[@]}"
   fi
  done
 done
done
echo "PASS public forward hostent C11/C++17 GNU/BSD signatures and POSIX-only exclusions"
