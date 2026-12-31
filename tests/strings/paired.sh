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
base=657c6e8bc36b30edc7d6956fb1fe0e716e9d9c3c345cd8a4a5f6eac696bd24b1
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
    cmp "$scratch/old/objs/stdio.o" "$WORK/run/objs/stdio.o"
    echo 'BODY stdio identical'
fi
export old
for lib in "$old" "$new"; do python3 tests/archive/size.py "$MUSL" "$lib"; done
size "$before" "$after"
sha256sum "$before" "$after"
for o in "$before" "$after"; do
    nm -SC --radix=d "$o" | grep -E ' (strchr|strchrnul|index|strcspn|strpbrk|strsep|strtok_r|strtok|strstr|velc::strings::verified_find::long_string)$' | awk '{print "BODY", $2, $4}'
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
python3 -u run.py | grep -E '^(PROBE|CHECKED|NS (strstr|strchr)/|SLOW)' | cut -c1-110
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
    RUN("strstr/one",65536,p=strstr(buf+7998,"b"),p==buf+8001);
    RUN("strstr/two",65536,p=strstr(buf+7998,"ab"),p==buf+8000);
    RUN("strstr/three",65536,p=strstr(buf+7998,"abc"),p==buf+8000);
    RUN("strstr/four",65536,p=strstr(buf+7998,"abcd"),p==buf+8000);
    RUN("strstr/miss",65536,p=strstr(buf+7998,"abqZ"),!p);
    RUN("memmem/bin",4096,p=memmem(buf,8192,"abcdefghijklmnopqrstuvwxyz",26),p==buf+8000);
    RUN("key/nul",4096,p=strchrnul(buf,42),p==buf+8192);
    RUN("key/index",4096,p=index(buf,98),p==buf+8001);
    RUN("key/cspn",4096,r=strcspn(buf,"b"),r==8001);
    RUN("key/pbrk",4096,p=strpbrk(buf,"b"),p==buf+8001);
    RUN("key/cspn-short",65536,r=strcspn(buf+7998,"b"),r==3);
    RUN("key/pbrk-short",65536,p=strpbrk(buf+7998,"b"),p==buf+8001);
    char *next;
    RUN("key/sep",4096,buf[8001]=98; next=buf; p=strsep(&next,"b"),p==buf && next==buf+8002 && !buf[8001]);
    RUN("key/token-r",4096,buf[8001]=98; p=strtok_r(buf,"b",&next),p==buf && !buf[8001]);
    RUN("key/token",4096,buf[8001]=98; p=strtok(buf,"b"),p==buf && !buf[8001]);
    buf[8001]=98;
'''
marker='    static wchar_t wide['
assert p.read_text().count(marker)==1
p.write_text(p.read_text().replace('#include <string.h>', '#include <string.h>\n#include <strings.h>').replace(marker,extra+marker))
PY
if [[ $(uname -m) == x86_64 ]]; then export old=$scratch/base/target/velc; else export old=$scratch/old/sdk/lib; fi
python3 -u run.py | grep -E '^(CHECKED|NS (strstr/|strcasestr/|memmem/bin|key/|strchr/)|SLOW)' | cut -c1-116
