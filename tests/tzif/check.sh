#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"
cd "$ROOT"
core=${1:-target/velc}
tmp=$(mktemp -d)
trap 'rm -rf -- "$tmp"' EXIT
mkdir "$tmp/files"
zones=()
fixtures=tests/tzif/fixtures
(cd "$fixtures"; sha256sum -c --quiet SHA256SUMS)
for zone in America_New_York Europe_Berlin Australia_Lord_Howe Asia_Tokyo Etc_UTC Asia_Kathmandu Pacific_Apia; do
    cp -- "$fixtures/$zone" "$tmp/files/$zone"
    zones+=("$tmp/files/$zone")
done
: > "$tmp/files/empty"
printf 'TZif2\0' > "$tmp/files/truncated"
python3 - "$tmp/files" <<'FIXTURES'
import pathlib, struct, sys
p=pathlib.Path(sys.argv[1])
def block(times,ids,types,abbr,leaps=0):
    return (b'TZif\0'+bytes(15)+struct.pack('>6I',0,0,leaps,len(times),len(types),len(abbr))
            +struct.pack('>'+'i'*len(times),*times)+bytes(ids)
            +b''.join(struct.pack('>iBB',*t) for t in types)+abbr)
(p/'bad-type').write_bytes(block([0],[2],[(0,0,0)],b'UTC\0'))
(p/'bad-order').write_bytes(block([5,-5],[0,0],[(0,0,0)],b'UTC\0'))
(p/'bad-abbreviation').write_bytes(block([],[],[(0,0,0)],b'ABCD'))
(p/'bad-leaps').write_bytes(block([],[],[(0,0,0)],b'UTC\0',1))
far=block([0],[0],[(2147483647,0,0)],b'FAR\0')
(p/'far-offset').write_bytes(far[:4]+b'1'+far[5:])
v1=block([],[],[(3600,0,0)],b'FIX\0')
(p/'valid-v1').write_bytes(v1)
(p/'historical-v1').write_bytes(v1[:4]+b'1'+v1[5:])
FIXTURES
musl="$MUSL_PREFIX/bin/musl-gcc"
"$musl" -std=c11 -O2 -fno-builtin -fno-pie -fstack-protector-all -Wall -Wextra -Werror -c tests/tzif/smoke.c -o "$tmp/files.o"
"$musl" -static -no-pie "$tmp/files.o" -o "$tmp/musl"
ld -static -z noexecstack -Map="$tmp/own.map" "$core/crt1.o" "$tmp/files.o" "$core/libvelc.a" -o "$tmp/velc"
test -z "$(nm -u "$tmp/velc")"
grep -Fq "$core/libvelc.a(timezone.o)" "$tmp/own.map"
if readelf -lW "$tmp/velc" | grep -E 'INTERP|DYNAMIC'; then exit 1; fi
check() {
    local expected=$1
    shift
    local rc=0
    timeout 12 env -i "$@" || rc=$?
    if [[ $rc != "$expected" ]]; then echo "TZif status=$rc, expected $expected" >&2; exit 1; fi
}
for impl in musl velc; do
    check 44 "$tmp/$impl" "${zones[@]}" "$tmp/files/historical-v1" >"$tmp/$impl.out"
    check 44 "$tmp/$impl" default >"$tmp/$impl.default"
done
for impl in musl velc; do check 44 "$tmp/$impl" "$tmp/files/far-offset" >"$tmp/$impl.far"; done
cmp "$tmp/musl.far" "$tmp/velc.far"
cmp "$tmp/musl.out" "$tmp/velc.out"
cmp "$tmp/musl.default" "$tmp/velc.default"
test "$(wc -c < "$tmp/velc.out")" = 31640112
check 45 "$tmp/velc" bad "$tmp/files/"{empty,truncated,bad-type,bad-order,bad-abbreviation,bad-leaps}
check 46 "$tmp/velc" rfc-v1 "$tmp/files/valid-v1"
echo "PASS TZif: seven pinned zone files, both v1 encodings, default local zone, mktime and malformed fixtures"
