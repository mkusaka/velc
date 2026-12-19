#!/usr/bin/env bash
set -euo pipefail
here=$(cd -- "$(dirname -- "$0")" && pwd)
source "$here/../../tools/env.sh"
core=$(realpath "${1:?candidate core}")
prior=
if [[ $# == 2 ]]; then prior=$(realpath "$2"); fi
test "$#" -le 2
m="$MUSL_PREFIX/lib"
w=$(mktemp -d); trap 'rm -rf -- "$w"' EXIT
: > "$w/hosts"; chmod 0444 "$w/hosts"
sha256sum "$w/hosts" > "$w/hosts.sha"
"$MUSL_PREFIX/bin/musl-gcc" -std=c11 -fno-builtin -fno-pie -O2 -Wall -Wextra -Werror \
    -c "$here/fixture.c" -o "$w/same.o"
wrap=(--wrap=open --wrap=__fopen_rb_ca --wrap=__res_send)
ld -static -z noexecstack "${wrap[@]}" -u __fopen_rb_ca -Map "$w/ref.map" -o "$w/ref" "$m/crt1.o" "$w/same.o" "$m/libc.a"
ld -static -z noexecstack "${wrap[@]}" -Map "$w/new.map" -o "$w/new" "$core/crt1.o" "$w/same.o" "$core/libvelc.a"
modes=(ref new)
if [[ -n "$prior" ]]; then
    ld -static -z noexecstack "${wrap[@]}" -Map "$w/old.map" -o "$w/old" "$prior/crt1.o" "$w/same.o" "$prior/libvelc.a"
    modes+=(old)
fi
grep -Fq 'libc.a(gethostbyaddr_r.lo)' "$w/ref.map"
for mode in "${modes[@]}"; do
    if [[ $mode != ref ]]; then grep -Fq 'libvelc.a(netdb.o)' "$w/$mode.map"; fi
    test -z "$(nm -u "$w/$mode")"
    if readelf -lW "$w/$mode" | grep -Eq 'INTERP|DYNAMIC'; then exit 1; fi
    env -i LC_ALL=C timeout --kill-after=1s 5s "$w/$mode" "$w/hosts" "$mode" >"$w/$mode.out" 2>"$w/$mode.err"
    test ! -s "$w/$mode.err"
    test "$(wc -l <"$w/$mode.out")" = 96
done
sha256sum -c --quiet "$w/hosts.sha"
cmp "$w/ref.out" "$w/new.out"
echo "98a3f24ae19a123da53376f9d1cdcf67d1e268b7627a64f9d5c9634070abf991  $w/new.out" | sha256sum -c --quiet -
if [[ -n "$prior" ]]; then
    python3 - "$w" <<'PY'
from pathlib import Path
import sys
p=Path(sys.argv[1])
changed=[(a,b) for a,b in zip((p/'old.out').read_text().splitlines(),
                            (p/'new.out').read_text().splitlines(),strict=True) if a!=b]
assert len(changed)==64
assert sum(b.split()[3]=="0" for _,b in changed)==32
assert sum(b.split()[3]=="34" for _,b in changed)==32
print('PASS prior reverse miss changed in 64 records: 32 numeric, 32 buffer limits')
PY
fi
echo 'PASS local reverse hostent synthetic no-answer: 96 exact records; hard errors and public controls retained'
