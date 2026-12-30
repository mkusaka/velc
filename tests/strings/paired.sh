#!/usr/bin/env bash
# Diagnostic only. Use the same object and CPU for current, prior and reference.
set -euo pipefail
if [[ $(uname -m) == x86_64 ]]; then
    source tools/env.sh
    export MUSL=$MUSL_PREFIX SDK=$PWD/target/velc
    new=$SDK; after=$new/velc.o
else
    new=${SDK:?}/lib; after=${WORK:?}/run/objs/core.o
fi
test -f "$after" && test -f "${MUSL:?}/lib/libc.a" && test -f "$new/crt1.o" || exit 2
base=b6564a47f2f373482f4b62f99dfbd74c384c58a35de923db5a201856a983c35f
survey=051dcd1355d21b6bdd9ae0abc2a4e53aef08777a1943473d1ff383a65ac277e6
slice=ac7869c7e740e1eaa2cb4455dc9478c62393be84fa13cf92d77c03a8277ed77c
scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT
git fetch --no-tags --depth=1 origin "$base" "$survey" "$slice"
mkdir "$scratch/base"
git archive "$base" | tar xf - -C "$scratch/base"
git archive "$survey" tests/survey-3 | tar xf - -C "$scratch"
git archive "$slice" tests/slice-survey | tar xf - -C "$scratch"
if [[ $(uname -m) == x86_64 ]]; then
    (cd "$scratch/base"; python3 tools/lab/quick.py; bash tools/quick-build.sh default)
    old=$scratch/base/target/velc; before=$old/velc.o
else
    (cd "$scratch/base"; tools/aarch64/check.sh "$scratch/old" "$REFS" "$VERUS" library)
    old=$scratch/old/sdk/lib; before=$scratch/old/objs/core.o
fi
export old
for lib in "$old" "$new"; do python3 tests/archive/size.py "$MUSL" "$lib"; done
size "$before" "$after"
sha256sum "$before" "$after"
for which in before after; do
    objcopy --dump-section .text.velc.wcscoll="$scratch/$which.bin" "${!which}" "$scratch/$which.o"
    test -s "$scratch/$which.bin"
    echo "BODY wcscoll $which $(wc -c < "$scratch/$which.bin") $(sha256sum "$scratch/$which.bin" | cut -d' ' -f1)"
done
cmp "$scratch/before.bin" "$scratch/after.bin"
for o in "$before" "$after"; do
    nm -SC --radix=d "$o" | grep -E ' (wcscmp|wcsncmp|wcscoll|__wcscoll_l)$' | awk '{print "BODY", $2, $4}'
done
cd "$scratch/tests/survey-3"
python3 - <<'PY'
from pathlib import Path
import re
names=sorted(set(re.findall(r'extern "C" fn (\w+)', '\n'.join(p.read_text() for p in Path('../../base/crates/velc-string/src').glob('*.rs')))))
assert len(names)>=60
p=Path('run.py')
s=p.read_text().split('    try:\n        timing()')[0]
s=s.replace("    compile_pair('main.c')", """    reference = libs[1]
    libs[1] = Path(os.environ.get('old',reference))
    compile_pair('main.c')""").replace('    compile_pair(source)', '''    libs[1] = reference
    compile_pair(source)
    os.rename('m', 'musl')
    libs[1] = Path(os.environ.get('old',reference))
    link()''').replace('    rows = checks[0].splitlines()', '''    assert run('./musl') == checks[0]
    rows = checks[0].splitlines()''')
s=s.split('    try:\n        timing()')[0]+'''    if os.environ.get('old'):
        compile_pair('main.c')
        for name in ['']+NAMES:
            link(name)
            totals = [sum(map(int,l.split()[:2])) for l in run('size','v','m').splitlines()[1:]]
            reference=libs[1]
            libs[1]=Path(os.environ['old'])
            link(name)
            libs[1]=reference
            prior=sum(map(int,run('size','m').splitlines()[1].split()[:2]))
            print('PROBE',name or 'empty',prior,*totals)
    timing()
'''.replace('NAMES',repr(names))
assert s.count('range(12)')==1 and s.count('len(t) == 12')==1
p.write_text(s.replace('range(12)','range(36)').replace('len(t) == 12','len(t) == 36'))
PY
python3 - <<'PY'
from pathlib import Path
p=Path('bench.c')
extra='''        if (len == 8) {
            RUN("wcscmp-empty", count, r = wcscmp(w+len,z+len), !r);
            RUN("wcscmp-one", count, r = wcscmp(w+len-1,z+len-1), !r);
            z[0] = L'c';
            RUN("wcscmp-first", count, r = wcscmp(w,z), r < 0);
            z[0] = w[0];
        }
        z[len-1] = L'c';
        RUN("wcscmp-late", count, r = wcscmp(w,z), r < 0);
        RUN("wcsncmp", count, r = wcsncmp(w,z,len-1), !r);
        RUN("wcscoll", count, r = wcscoll(w,z), r < 0);
        z[len-1] = w[len-1];
'''
marker='        RUN("wcschr",'
assert p.read_text().count(marker)==1
p.write_text(p.read_text().replace(marker,extra+marker))
PY
if [[ $(uname -m) == x86_64 ]]; then export old=$scratch/base/target/velc; else export old=$scratch/old/sdk/lib; fi
python3 -u run.py | grep -E '^(CHECKED|NS (wcscmp|wcsncmp|wcscoll)/|SLOW)'
