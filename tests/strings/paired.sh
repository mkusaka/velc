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
base=30e97ed4885bafe0b2f41907f72f1b4cd89760b39d80c4ad38a6ce30f4ce6b39
prior=05bf78268e4dd5a7953dfe5da52d8862ac65c2ee139318780276dae1debb3cf7
survey=051dcd1355d21b6bdd9ae0abc2a4e53aef08777a1943473d1ff383a65ac277e6
slice=ac7869c7e740e1eaa2cb4455dc9478c62393be84fa13cf92d77c03a8277ed77c
scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT
git fetch --no-tags --depth=1 origin "$base" "$survey" "$slice" "$prior"
mkdir "$scratch/base" "$scratch/prior"
git archive "$prior" | tar xf - -C "$scratch/prior"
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
for o in "$before" "$after"; do
    nm -SC --radix=d "$o" | grep -E ' (memmem|strstr|strcasestr|velc::strings::verified_find::(long_string|short_string))$' | awk '{print "BODY", $2, $4}'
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
p.write_text(s)
PY
if [[ $(uname -m) == aarch64 ]]; then
    (cd "$scratch/prior"; tools/aarch64/check.sh "$scratch/stage7" "$REFS" "$VERUS" library)
    sha256sum "$scratch/stage7/objs/core.o"
    cmp "$scratch/stage7/objs/core.o" "$after"
    old=$scratch/stage7/sdk/lib python3 -u run.py | grep -E '^(CHECKED|NS strcpy/|SLOW)' | cut -c1-110
fi
python3 -u run.py | grep -E '^(PROBE|CHECKED|NS strstr/|SLOW)' | cut -c1-110
unset old
python3 -u run.py | grep -E '^(CHECKED|NS (str|wcs))' | awk '{print "VS", $2, $5, $6}'
python3 - <<'PY'
from pathlib import Path
p=Path('bench.c')
extra='''    static char buf[8193];
    memset(buf,'a',8192); memcpy(buf+8000,"abcdefghijklmnopqrstuvwxyz",26);
    RUN("strstr/long-hit8192",4096,p=strstr(buf,"abcdefghijklmnopqrstuvwxyz"),p==buf+8000);
    RUN("strstr/long-miss8192",4096,p=strstr(buf,"abcdefghijklmnopqrstuvwxyz!"),!p);
    RUN("strcasestr/long-hit8192",512,p=strcasestr(buf,"ABCDEFGHIJKLMNOPQRSTUVWXYZ"),p==buf+8000);
    RUN("strcasestr/long-miss8192",512,p=strcasestr(buf,"ABCDEFGHIJKLMNOPQRSTUVWXYZ!"),!p);
    RUN("strcasestr/short-hit",65536,p=strcasestr(buf+7998,"ABC"),p==buf+8000);
'''
marker='    static wchar_t wide['
assert p.read_text().count(marker)==1
p.write_text(p.read_text().replace(marker,extra+marker))
PY
if [[ $(uname -m) == x86_64 ]]; then export old=$scratch/base/target/velc; else export old=$scratch/old/sdk/lib; fi
python3 -u run.py | grep -E '^(CHECKED|NS (strstr/long|strcasestr/)|SLOW)' | cut -c1-116
