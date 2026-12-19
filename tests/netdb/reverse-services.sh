#!/usr/bin/env bash
set -euo pipefail
C=$(realpath "$1"); M=$(realpath "$2"); P=
[[ $# -lt 3 ]] || P=$(realpath "$3")
cd "$(dirname "$0")/../.."; W=$(mktemp -d);trap 'rm -rf "$W"' EXIT
python3 - "$W/services" <<'PY'
from pathlib import Path
import sys
p=Path(sys.argv[1])
v=[b'vertical\v401/tcp',b'vudp\v402/udp',b'leadingzero 00403/tcp',b'tab\t404/tcp alias # comment',b'plus +405/tcp',b'suffix 406/tcpBAD',b'\tleading 407/tcp',b'form\f408/tcp']
p.write_bytes(b''.join(x+b'\n'+f'192-fallback-{i} {400+i}/{"udp" if i==2 else "tcp"}\n'.encode() for i,x in enumerate(v,1))+b'out-of-range 65536/tcp\nmax-width 65535/tcp\n')
PY
chmod 0444 "$W/services"
cc -nostdinc -isystem abi/musl/include -O2 -fno-builtin -fno-pie -Wall -Wextra -Werror -c tests/netdb/reverse-services.c -o "$W/check.o"
wrap=(--wrap=open --wrap=__fopen_rb_ca --wrap=malloc --wrap=calloc)
ld -static -z noexecstack "${wrap[@]}" -u __fopen_rb_ca -o "$W/ref" "$M/crt1.o" "$W/check.o" "$M/libc.a"
ld -static -z noexecstack "${wrap[@]}" -o "$W/next" "$C/crt1.o" "$W/check.o" "$C/libvelc.a"
targets=(ref next)
if [[ -n "$P" ]];then
 ld -static -z noexecstack "${wrap[@]}" -o "$W/prior" "$P/crt1.o" "$W/check.o" "$P/libvelc.a"
 targets+=(prior)
fi
for t in "${targets[@]}";do env -i LC_ALL=C timeout 10 "$W/$t" "$W/services" >"$W/$t.out";done
python3 - "$W" <<'PY'
from pathlib import Path
import sys
p=Path(sys.argv[1])
r,n=[(p/(v+'.out')).read_text().splitlines() for v in ('ref','next')]
# Pin the observed strict velc outputs, not musl equivalence, for these forms.
locked={5:'5:14:3139322d66616c6c6261636b2d35',
        6:'6:14:3139322d66616c6c6261636b2d36',
        7:'7:7:6c656164696e67'}
assert len(r)==len(n)==9
for i,(pin,new) in enumerate(zip(r,n),1):
 if i in locked:
  assert new==locked[i] and pin!=new,(i,pin,new,locked[i])
 else:
  assert new==pin,(i,pin,new)
prior=p/'prior.out'
if prior.exists():
 o=prior.read_text().splitlines()
 assert len(o)==9
 assert [i for i,(new,old) in enumerate(zip(n,o),1) if new!=old]==[1,2]
print('PASS guarded static reverse services: 6 ordinary pinned exact incl 2 fixed VT rows; 3 outside-grammar prior locks')
PY
