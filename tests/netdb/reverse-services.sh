#!/usr/bin/env bash
set -euo pipefail
C=$(realpath "$1"); M=$(realpath "$2"); P=
[[ $# -lt 3 ]] || P=$(realpath "$3")
cd "$(dirname "$0")/../.."; W=$(mktemp -d);trap 'rm -rf "$W"' EXIT
python3 - "$W/services" <<'PY'
from pathlib import Path
import sys
p=Path(sys.argv[1])
rows=[
 (b'vertical\v401/tcp',401,'tcp'),(b'vudp\v402/udp',402,'udp'),
 (b'leadingzero 00403/tcp',403,'tcp'),(b'tab\t404/tcp alias # comment',404,'tcp'),
 (b'plus +405/tcp',405,'tcp'),(b'suffix 406/tcpBAD',406,'tcp'),
 (b'\tleading 407/tcp',407,'tcp'),(b'form\f408/tcp',408,'tcp'),
 (b'plus-max +65535/tcp',65535,'tcp'),(b'plus-zero +0/tcp',0,'tcp'),
 (b'plus-udp +00415/udp',415,'udp'),(b'minus -412/tcp',412,'tcp'),
 (b'lone +/tcp',413,'tcp'),(b'double ++414/tcp',414,'tcp'),
 (b'mixed +-416/tcp',416,'tcp'),(b'space + 417/tcp',417,'tcp'),
 (b'minus-zero -0/udp',0,'udp'),(b'plus-suffix +418/tcpBAD',418,'tcp'),
 (b'max-width 65535/udp',65535,'udp')]
p.write_bytes(b'out-of-range 65536/udp\n'+b''.join(
 line+b'\n'+f'192-fallback-{i} {port}/{proto}\n'.encode()
 for i,(line,port,proto) in enumerate(rows,1)))
PY
chmod 0444 "$W/services"
cc -nostdinc -isystem abi/musl/include -O2 -fno-builtin -fno-pie -Wall -Wextra -Werror -c tests/netdb/reverse-services.c -o "$W/check.o"
# velc opens its tables with a private entry, so that goes to the fixture too.
wrap=(--wrap=open --wrap=__velc_open_plain --defsym=__wrap___velc_open_plain=__wrap_open --wrap=__fopen_rb_ca --wrap=malloc --wrap=calloc)
ld -static -z noexecstack "${wrap[@]}" -u __fopen_rb_ca -o "$W/ref" "$M/crt1.o" "$W/check.o" "$M/libc.a"
ld -static -z noexecstack "${wrap[@]}" -o "$W/next" "$C/crt1.o" "$W/check.o" "$C/libvelc.a"
targets=(ref next)
if [[ -n "$P" ]];then
 ld -static -z noexecstack "${wrap[@]}" -o "$W/prior" "$P/crt1.o" "$W/check.o" "$P/libvelc.a"
 targets+=(prior)
fi
before=$(sha256sum -- "$W/services")
for t in "${targets[@]}"; do
 env -i LC_ALL=C timeout 10 "$W/$t" "$W/services" >"$W/$t.out" 2>"$W/$t.err"
 test ! -s "$W/$t.err"
done
test "$(sha256sum -- "$W/services")" = "$before"
python3 - "$W" <<'PY'
from pathlib import Path
import sys
p=Path(sys.argv[1])
r,n=[(p/(v+'.out')).read_text().splitlines() for v in ('ref','next')]
# All outcomes are checked for an exact key, name, length and ASCII bytes.
def row(i,name):
 return f'{i}:{len(name)}:{name.encode().hex()}'
fallback=lambda i: f'192-fallback-{i}'
n_names=['vertical','vudp','leadingzero','tab','plus',fallback(6),'leading','form',
         'plus-max','plus-zero','plus-udp',fallback(12),fallback(13),fallback(14),
         fallback(15),fallback(16),fallback(17),fallback(18),'max-width']
differences={6:'suffix',7:fallback(7),17:'minus-zero',18:'plus-suffix'}
r_names=[differences.get(i,v) for i,v in enumerate(n_names,1)]
assert n==[row(i,v) for i,v in enumerate(n_names,1)],n
assert r==[row(i,v) for i,v in enumerate(r_names,1)],r
prior=p/'prior.out'
if prior.exists():
 o=prior.read_text().splitlines()
 expected=[row(i,fallback(i) if i in {5,9,10,11} else v)
           for i,v in enumerate(n_names,1)]
 assert o==expected,o
print('PASS guarded static reverse services: 15 exact (4 repaired plus rows), 4 documented grammar differences')
PY
