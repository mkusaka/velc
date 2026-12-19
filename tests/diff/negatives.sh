#!/usr/bin/env bash
set -euo pipefail
self=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
musl=$(realpath "${1:?Specify pinned musl libc.so}")
out=${2:-"$self/negative-results"}
mkdir -p -- "$out"
out=$(realpath "$out")
cc=${CC:-cc}
"$cc" -std=c11 -O2 -Wall -Wextra -Werror -fno-builtin -fno-tree-loop-distribute-patterns "$self/diff.c" -ldl -o "$out/harness"
cat >"$out/fixture.c" <<'C'
#include <stddef.h>
#include <stdint.h>
// Test fixtures only. None of these implementations is used by velc.
int fixture_marker(void) { return 1; }
#ifndef MISSING
void *memcpy(void *d,const void *s,size_t n) {
    unsigned char *dst=d; const unsigned char *src=s;
#ifdef BAD_GUARD
    if(n) (void)*(const volatile unsigned char *)(src+n);
#endif
    for(size_t i=0;i<n;i++) dst[i]=src[i];
    return d;
}
void *memmove(void *d,const void *s,size_t n) {
    unsigned char *dst=d; const unsigned char *src=s;
    if((uintptr_t)dst>(uintptr_t)src)
        for(size_t i=n;i>0;i--) dst[i-1]=src[i-1];
    else
        for(size_t i=0;i<n;i++) dst[i]=src[i];
    return d;
}
void *memset(void *d,int v,size_t n) {
    unsigned char *dst=d;
    for(size_t i=0;i<n;i++) dst[i]=(unsigned char)v;
    return d;
}
int memcmp(const void *a,const void *b,size_t n) {
    const unsigned char *x=a,*y=b;
    for(size_t i=0;i<n;i++) if(x[i]!=y[i]) {
#ifdef SIGN_ONLY
        return x[i]<y[i]?-1:1;
#else
        return (int)x[i]-(int)y[i];
#endif
    }
    return 0;
}
#endif
C
for d in GOOD BAD_GUARD SIGN_ONLY MISSING; do
    if [[ $d == MISSING ]]; then
        "$cc" -shared -fPIC -O2 -fno-builtin -D"$d" "$out/fixture.c" -Wl,--no-as-needed -lc -o "$out/$d.so"
    else
        "$cc" -shared -fPIC -O2 -fno-builtin -nostdlib -D"$d" "$out/fixture.c" -o "$out/$d.so"
    fi
done
python3 - "$out" <<'PY'
import resource
import subprocess
import sys
from pathlib import Path
out=Path(sys.argv[1])
resource.setrlimit(resource.RLIMIT_CORE,(0,0))
def run(fixture, mode):
    return subprocess.run([out/'harness',out/f'{fixture}.so',mode],capture_output=True,check=False)
assert run('GOOD','guard-negative').returncode == 5, 'good fixture rejected near guard'
assert run('BAD_GUARD','guard-negative').returncode == -11, 'overread not caught by guard page'
missing=run('MISSING','sign')
assert missing.returncode == 1 and b'wrong owner: memcpy' in missing.stderr, missing.stderr
print('PASS guard positive/one-byte-overread negative and dependency fallback negative')
PY
"$self/run.sh" "$musl" "$out/GOOD.so" "$out/good" >"$out/good.log"
set +e
"$self/run.sh" "$musl" "$out/SIGN_ONLY.so" "$out/sign-only" >"$out/sign-only.log" 2>&1
status=$?
set -e
if [[ $status != 1 ]] || ! grep -Eq 'differ: (byte|char)' "$out/sign-only.log"; then
    echo "incorrect memcmp magnitude did not fail exact comparison" >&2
    cat "$out/sign-only.log" >&2
    exit 1
fi
printf 'PASS correct controls and musl-exact magnitude regression (sign still correct)\n'
