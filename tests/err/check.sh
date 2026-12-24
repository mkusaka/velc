#!/usr/bin/env bash
set -euo pipefail
here=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
root=$(cd -- "$here/../.." && pwd)
core=$(realpath "${1:?candidate artifacts}")
musl=$(realpath "${2:?pinned musl prefix}")
out=$(mktemp -d); trap 'rm -rf -- "$out"' EXIT
export VELC_OUT="$core"
cd "$out"
# One actual SDK C input object across all four distinct ELF link profiles.
bash "$root/tools/velc-cc" --velc-dynamic -std=c11 -fno-builtin -O2 -Wall -Wextra -Werror -c "$here/fixture.c" -o pair.o
"$musl/bin/musl-gcc" -static -no-pie pair.o -o musl
bash "$root/tools/velc-cc" -Wl,-Map=velc.map pair.o -o velc
bash "$root/tools/velc-cc" -static-pie pair.o -o pie
bash "$root/tools/velc-cc" --velc-dynamic pair.o -o owned
grep -F 'libvelc.a(stdio.o)' velc.map >/dev/null
grep -F 'libvelc.a(runtime.o)' velc.map >/dev/null
test -z "$(nm -u velc)"
test -z "$(nm -u pie)"
readelf -lW owned | grep -F "Requesting program interpreter: $core/libc.so]" >/dev/null
# Python 3.13's posix_spawn rejects an empty argv[0] before reaching
# execve. This host-only launcher supplies the original argv to the kernel
# for that case; the four linked fixtures above are unchanged.
cc -std=c11 -O2 -Wall -Wextra -Werror "$here/exec-with-argv0.c" -o exec-with-argv0
python3 - "$out" <<'PY'
from pathlib import Path
import subprocess,sys
root=Path(sys.argv[1])
env={"LC_ALL":"C"}
profiles=("musl","velc","pie","owned")
cases=[("fixture/tree/leaf",k,40+i) for i,k in enumerate(("err","errx","verr","verrx"))]
cases +=[(name,"warn",0) for name in ("fixture/tree/leaf","plain","//","", "tail/")]
cases +=[("fixture/stderr",k,0) for k in ("wide","failformat","closed")]
def run_empty_path(p, argv0, mode):
    return subprocess.run([root/"exec-with-argv0",root/p,argv0,mode],
                          timeout=10,capture_output=True,env=env)

def require_empty_names(r, p):
    if not r.stdout.startswith(b"[] []\n"):
        raise ValueError(f"{p}: non-empty observed program names for empty argv[0]")

for argv0, mode, code in cases:
    expected=None
    for p in profiles:
        if argv0 == "":
            r=run_empty_path(p,argv0,mode)
            require_empty_names(r,p)
        else:
            r=subprocess.run([argv0,mode],executable=root/p,timeout=10,capture_output=True,env=env)
        assert r.returncode==code,(p,argv0,mode,r.returncode,r.stderr[:200])
        assert r.stdout.endswith(b"exit-stdout\n"),(p,mode,r.stdout)
        observed=r.stdout,r.stderr
        if expected is None:
            expected=observed
        else:
            assert observed==expected,(p,argv0,mode,expected,observed)
# The very same exec launcher with a nonempty substituted name must
# reach the reference fixture and be rejected by the absolute witness,
# not merely by a comparison between the four otherwise equal profiles.
substituted=run_empty_path("musl","not-empty","warn")
assert substituted.returncode==0 and substituted.stdout.startswith(b"[not-empty] [not-empty]\n")
try:
    require_empty_names(substituted,"musl")
except ValueError as e:
    assert str(e)=="musl: non-empty observed program names for empty argv[0]"
else:
    raise AssertionError("empty argv[0] witness accepted nonempty substitution")
print("PASS empty argv[0] observed as [] [] in all four profiles; nonempty substitution rejected")
for p in profiles[1:]:
    r=subprocess.run(["thread-test","threads"],executable=root/p,timeout=10,capture_output=True,env=env)
    expected=[f"thread-test: thread {i}/{j}".encode() for i in range(4) for j in range(64)]
    lines=r.stderr.splitlines()
    assert r.returncode==0 and lines[-1:]==[b"exit-stderr"] and sorted(lines[:-1])==sorted(expected), (p,r.returncode,lines[:8])
print("PASS 256 contiguous records emitted from four native threads per candidate linkage")
print(f"PASS {len(cases)} exact diagnostic, stderr, program names and ordinary-exit cases in four link profiles")
PY
for dso in "$core/libc.so" "$musl/lib/libc.so"; do
  # readelf values are text. Hex strings such as 000...e5740 otherwise
  # compare numerically as equal zero in awk, even for different addresses.
  readelf --dyn-syms -W "$dso" | awk '
    $4=="OBJECT" && $6=="DEFAULT" && $3==8 {
      if ($8=="__progname" && $5=="GLOBAL") a="ELF:" $2;
      if ($8=="__progname_full" && $5=="GLOBAL") b="ELF:" $2;
      if ($8=="program_invocation_short_name" && $5=="WEAK") c="ELF:" $2;
      if ($8=="program_invocation_name" && $5=="WEAK") d="ELF:" $2;
    } END {exit !(a!="" && b!="" && a==c && b==d && a!=b)}'
done
# One actual dynamic ELF/DSO pair across reference and candidate: an initial
# dependency constructor observes argv and can update the short-name alias.
"$musl/bin/musl-gcc" -std=c11 -O2 -fPIC -shared -Wl,--hash-style=gnu,-soname,liberrdep.so,-z,now,-z,relro "$here/dependency.c" -o liberrdep.so
"$musl/bin/musl-gcc" -std=c11 -O2 -fPIC -pie -Wl,--export-dynamic,-z,now,-z,relro,"--dynamic-linker,$out/provider" '-Wl,-rpath,$ORIGIN' "$here/dependency_main.c" -L"$out" -Wl,--no-as-needed,-l:liberrdep.so -o linked-dependency
for profile in reference owned; do
    so="$musl/lib/libc.so"
    [[ $profile != owned ]] || so="$core/libc.so"
    ln -sfn "$so" provider
    timeout 10 env -i LC_ALL=C bash -c 'exec -a private/child "$1"' bash "$out/linked-dependency" >"$profile.dep.out" 2>"$profile.dep.err"
    test ! -s "$profile.dep.out"
    printf 'dependency-override: constructor name retained\n' | cmp - "$profile.dep.err"
done
echo 'PASS an initial dependency constructor observes argv and its alias mutation survives main startup'
