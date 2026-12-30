#!/usr/bin/env bash
# Diagnostic suite only. Compare two native builds on a single pinned processor.
set -euo pipefail
scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT
compare() {
    local base=4acb9f71aae6f5a1d0691bca95ee22fd7683dc3005b251992b55eea49ea68e5c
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
        nm -S --radix=d "$o" | grep -E ' (strcpy|__stpcpy|strrchr|strstr|wcslen|wcschr|wcscmp)$'
    done
    objdump -d --disassemble=strcpy "$after" | grep -A55 '<strcpy>:'
    if [[ $(uname -m) == x86_64 ]]; then
        CARGO_NET_OFFLINE=false CARGO_TARGET_DIR="$scratch/ledger" python3 tools/ledger/ledger.py --keys string >"$scratch/keys"
        grep -E ':(strcpy|stpcpy|copy_string|quiet16|strrchr|rindex|find_last|strstr|wcslen|wcschr|wcscmp):' "$scratch/keys" | cut -f1,2
    fi
    cd "$scratch/tests/survey-3"
    python3 - <<'PY'
from pathlib import Path
p = Path('bench.c')
s = p.read_text()
needle = '        RUN("strrchr",'
assert s.count(needle) == 1
p.write_text(s.replace(needle, '        RUN("stpcpy", count, p = stpcpy(y, x), p == y+len && !memcmp(x,y,len+1));\n'+needle))
p = Path('run.py')
s = p.read_text().split('    try:\n        timing()')[0]
s = s.replace('    compile_pair(source)', '''    compile_pair(source)
    os.rename('m', 'musl')
    libs[1] = Path(os.environ['old'])
    link()''').replace('    rows = checks[0].splitlines()', '''    assert run('./musl') == checks[0]
    rows = checks[0].splitlines()''')
p.write_text(s+'    timing()\n')
PY
    python3 -u run.py | grep -E '^(CHECKED|ROUND|NS (strcpy|stpcpy|strrchr|strstr|wcslen|wcschr|wcscmp|dirname)|SLOW)' | cut -c1-170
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
