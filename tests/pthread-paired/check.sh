#!/usr/bin/env bash
# No ambient IPC: test processes share only their own new anonymous memfd.
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT"
core=$(realpath "${1:-target/velc}")
reference=$(realpath "$MUSL_SO")
cc="$MUSL_PREFIX/bin/musl-gcc"
d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
out="$ROOT/target/tests/pthread-paired.json"
mkdir -p "$(dirname "$out")";rm -f -- "$out"
sha256sum -c tests/pthread-paired/sources.sha256
! readelf -ldW "$core/libc.so" | grep -Eq 'NEEDED|INTERP'
for item in pdefault:70 pshared-barrier:71;do
 s=${item%:*};want=${item#*:}
 mkdir "$d/$s";p="$d/$s"
 ccflags=();ldflags=()
 if [[ $s == pdefault ]];then ccflags=(-Wl,-z,stack-size=196608);ldflags=(-z stack-size=196608);fi
 "$cc" -std=c11 -fPIE -O2 -Wall -Wextra -Werror -c "tests/$s/smoke.c" -o "$p/app.o"
 "$cc" -static -no-pie "${ccflags[@]}" "$p/app.o" -o "$p/musl"
 ld -static -z noexecstack "${ldflags[@]}" -Map="$p/archive.map" "$core/crt1.o" "$p/app.o" "$core/libvelc.a" -o "$p/velc"
 component=pattr;if [[ $s == pshared-barrier ]]; then component=thread_sync_extra; fi
 grep -Fq "libvelc.a($component.o)" "$p/archive.map"
 test -z "$(nm -u "$p/velc")"
 for owner in musl velc;do ! readelf -ldW "$p/$owner" | grep -Eq 'NEEDED|INTERP';done
 "$cc" -pie "${ccflags[@]}" "-Wl,--dynamic-linker,$p/provider" "$p/app.o" -o "$p/owned"
 test "$(readelf -dW "$p/owned"|sed -n 's/.*NEEDED.*\[\(.*\)\].*/\1/p')" = libc.so
 readelf -lW "$p/owned"|grep -Fq "Requesting program interpreter: $p/provider"
 if [[ $s == pdefault ]];then
   for name in musl velc owned;do readelf -lW "$p/$name"|awk '$1=="GNU_STACK" && $6 ~ /^0x0*30000$/ {ok=1} END {exit !ok}';done
 fi
 before=$(sha256sum "$p/owned")
 for owner in musl velc;do
   so="$reference";if [[ $owner == velc ]];then so="$core/libc.so";fi
   ln -sfn "$so" "$p/provider";test "$(realpath "$p/provider")" = "$so"
   for form in static owned;do
      exe="$p/$owner";if [[ $form == owned ]];then exe="$p/owned";fi
      mkdir "$p/$owner-$form-dir";rc=0
      (cd "$p/$owner-$form-dir";timeout --kill-after=2 15 env -i LC_ALL=C "$exe") >"$p/$owner-$form.log" 2>&1||rc=$?
      [[ $rc == "$want" ]]||{ cat "$p/$owner-$form.log" >&2;echo "$s $owner $form: expected $want, got $rc" >&2;exit 1; }
      cmp "$p/musl-static.log" "$p/$owner-$form.log"
      [[ $(sha256sum "$p/owned") == "$before" ]]
   done
 done
 sha256sum "$p/app.o" "$p/owned" >"$p/objects.sha256"
done
python3 - "$d" "$out" "$core" "$reference" <<'PY'
from hashlib import sha256
from pathlib import Path
import json,sys
p,out,core,ref=map(Path,sys.argv[1:])
def digest(f):return sha256(f.read_bytes()).hexdigest()
suites={}
for suite,want in (("pdefault",70),("pshared-barrier",71)):
 s=p/suite
 suites[suite]=dict(source=digest(Path("tests")/suite/"smoke.c"),c_object=digest(s/"app.o"),
    pie=digest(s/"owned"),results={owner+"-"+form:want for owner in ("musl","velc") for form in ("static","owned")},
    gnu_stack_bytes=196608 if suite=="pdefault" else None,
    shared_fixture="single private memfd, distinct virtual mappings, local fork" if suite=="pshared-barrier" else None)
out.write_text(json.dumps(dict(suites=suites,archive=digest(core/"libvelc.a"),
    interpreter=digest(core/"libc.so"),musl_interpreter=digest(ref)),indent=2)+"\n")
PY
echo "PASS pthread paired native: stack-request 196608 and process-shared barrier with distinct mapped addresses, same-object static and owned PIE"
