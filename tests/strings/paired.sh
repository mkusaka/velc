#!/usr/bin/env bash
# Diagnostic suite only. Compare two native builds on a single pinned processor.
set -euo pipefail
scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT
compare() {
    local base=b381ed8c237b2970eefa0d3fa419297784b09849b52e21513894581290720de6
    local survey=051dcd1355d21b6bdd9ae0abc2a4e53aef08777a1943473d1ff383a65ac277e6
    local slice=ac7869c7e740e1eaa2cb4455dc9478c62393be84fa13cf92d77c03a8277ed77c
    git fetch --no-tags --depth=1 origin "$base" "$survey" "$slice"
    mkdir "$scratch/base"
    git archive "$base" | tar xf - -C "$scratch/base"
    git archive "$survey" tests/survey-3 | tar xf - -C "$scratch"
    git archive "$slice" tests/slice-survey | tar xf - -C "$scratch"
    if [[ $(uname -m) == x86_64 ]]; then
        source tools/env.sh
        export MUSL=$MUSL_PREFIX SDK=$PWD/target/velc
        (cd "$scratch/base"; python3 tools/lab/quick.py; bash tools/quick-build.sh default)
        old=$scratch/base/target/velc; new=$SDK; before=$old/velc.o; after=$new/velc.o
    else
        (cd "$scratch/base"; tools/aarch64/check.sh "$scratch/old" "$REFS" "$VERUS" library)
        old=$scratch/old/sdk/lib; new=$SDK/lib; before=$scratch/old/objs/core.o; after=$WORK/run/objs/core.o
    fi
    export old
    for lib in "$old" "$new"; do python3 tests/archive/size.py "$MUSL" "$lib"; done
    size "$before" "$after"
    sha256sum "$before" "$after"
    for o in "$before" "$after"; do
        nm -SC --radix=d "$o" | grep -E ' (memmem|strstr|strcasestr|strpbrk|strcspn|strspn|velc::strings::verified_find::(long_string|short_string))$'
    done
    python3 verification/entries.py "$(uname -m)" --print "$after" | grep -E '^(strstr|memmem|strcasestr|strpbrk|strcspn|strspn)[[:space:]]'
    objdump -dC "$after" | grep -A20 -E '<(memmem|strpbrk|strcspn|strspn)>:' || true
    if [[ $(uname -m) == x86_64 ]]; then
        CARGO_NET_OFFLINE=false CARGO_TARGET_DIR="$scratch/ledger" python3 tools/ledger/ledger.py --keys string >"$scratch/keys"
        grep -E '/(extended|verified_find|lib|verified_scan).rs:(memmem|strstr|first_start|matches|short_string|skip_starts|strpbrk|strcspn|strspn|span|scan_set|skip_set):' "$scratch/keys" | cut -f1,2
    fi
    cd "$scratch/tests/survey-3"
    python3 - <<'PY'
from pathlib import Path
p = Path('run.py')
s = p.read_text().split('    try:\n        timing()')[0]
s = s.replace("    compile_pair('main.c')", """    reference = libs[1]
    libs[1] = Path(os.environ['old'])
    compile_pair('main.c')""").replace('    compile_pair(source)', '''    libs[1] = reference
    compile_pair(source)
    os.rename('m', 'musl')
    libs[1] = Path(os.environ['old'])
    link()''').replace('    rows = checks[0].splitlines()', '''    assert run('./musl') == checks[0]
    rows = checks[0].splitlines()''')
p.write_text(s+'    timing()\n')
PY
    python3 -u run.py | grep -E '^(CHECKED|NS strstr/8|SLOW)' | cut -c1-110
    python3 - <<'PY'
from pathlib import Path
p=Path('bench.c')
extra='''    static char buf[8193];
    size_t k;
    memset(buf,'a',sizeof buf); memcpy(buf+4093,"aab",3);
    RUN("memmem/short-hit4096", 4096, p = memmem(buf,4096,"aaab",4), p == buf+4092);
    RUN("memmem/short-miss4096", 4096, p = memmem(buf,4096,"aaac",4), !p);
    memcpy(buf+8000,"abcdefghijklmnopqrstuvwxyz",26);
    RUN("memmem/long-hit8192", 4096, p = memmem(buf,8192,"abcdefghijklmnopqrstuvwxyz",26), p == buf+8000);
    buf[8192]=0;
    RUN("strstr/long-hit8192", 4096, p = strstr(buf,"abcdefghijklmnopqrstuvwxyz"), p == buf+8000);
    RUN("strstr/long-miss8192", 4096, p = strstr(buf,"abcdefghijklmnopqrstuvwxyz!"), !p);
    buf[0]=0;
    RUN("memmem/embedded8192", 4096, p = memmem(buf,8192,"abcdefghijklmnopqrstuvwxyz",26), p == buf+8000);
    memset(buf,'a',1024); buf[1024] = ':'; buf[1025] = 0;
    RUN("strspn/dense1024", 8192, k = strspn(buf,"abcd-_"), k == 1024);
    RUN("strcspn/dense1024", 8192, k = strcspn(buf,":,;"), k == 1024);
    RUN("strpbrk/dense1024", 8192, p = strpbrk(buf,":,;"), p == buf+1024);
    RUN("strspn/single1024", 8192, k = strspn(buf,"a"), k == 1024);
    RUN("strcspn/single1024", 8192, k = strcspn(buf,":"), k == 1024);
    RUN("strpbrk/single1024", 8192, p = strpbrk(buf,":"), p == buf+1024);
    char set[] = {1, 65, (char)129, (char)193, 0};
    for(int j=0; j<1024; j++) buf[j] = set[j%4];
    RUN("strspn/mixed1024", 8192, k = strspn(buf,set), k == 1024);
    RUN("strcspn/mixed1024", 8192, k = strcspn(buf,":,;"), k == 1024);
    RUN("strpbrk/mixed1024", 8192, p = strpbrk(buf,":,;"), p == buf+1024);
'''
marker='    static wchar_t wide['
assert p.read_text().count(marker)==1
p.write_text(p.read_text().replace(marker,extra+marker))
PY
    python3 -u run.py | grep -E '^(CHECKED|NS (memmem|strstr/long|strspn|strcspn|strpbrk)|SLOW)' | cut -c1-116
}
notice() {
    python3 - "$scratch/result" <<'PY'
from pathlib import Path
import sys
text = Path(sys.argv[1]).read_text()[-31000:]
for i in range(0, len(text), 3100):
    print('::notice title=result %02d::' % (i//3100) + text[i:i+3100].replace('%','%25').replace('\r','%0D').replace('\n','%0A'))
PY
    rm -rf "$scratch"
}
trap notice EXIT
(compare) 2>&1 | tee "$scratch/result"
