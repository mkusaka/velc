#!/usr/bin/env bash
set -euo pipefail
C=$(realpath "$1"); M=$(realpath "$2")
cd "$(dirname "$0")/../..";W=$(mktemp -d);trap 'rm -rf "$W"' EXIT
python3 - "$W/hosts" <<'PY'
from pathlib import Path
import sys
v=[b' 192.0.2.1 leading',b'192.0.2.2\vvertical',b'192.0.2.3 alpha\vother',b'192.0.2.4 caf\xc3\xa9',b'192.0.2.5 '+b'x'*255,b'192.0.2.6 vanilla # fixture']
Path(sys.argv[1]).write_bytes(b''.join(x+b'\n'+f'192.0.2.{i} fallback-{i}\n'.encode() for i,x in enumerate(v,1)))
PY
cc -nostdinc -isystem abi/musl/include -O2 -fno-builtin -fno-pie -Wall -Wextra -Werror -c tests/netdb/reverse-local.c -o "$W/check.o"
# velc opens its tables with a private entry, so that goes to the fixture too.
wrap=(--wrap=open --wrap=__velc_open_plain --defsym=__wrap___velc_open_plain=__wrap_open --wrap=__fopen_rb_ca --wrap=malloc --wrap=calloc)
ld -static -z noexecstack "${wrap[@]}" -u __fopen_rb_ca -o "$W/ref" "$M/crt1.o" "$W/check.o" "$M/libc.a"
ld -static -z noexecstack "${wrap[@]}" -o "$W/velc" "$C/crt1.o" "$W/check.o" "$C/libvelc.a"
for t in ref velc;do env -i LC_ALL=C timeout 10 "$W/$t" "$W/hosts" >"$W/$t.out";done
cmp "$W/ref.out" "$W/velc.out"
[[ $(wc -l <"$W/ref.out") == 6 ]]
printf 'PASS six local reverse hosts rows, network denied, guarded output, same static C object\n'
