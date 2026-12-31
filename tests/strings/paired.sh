#!/usr/bin/env bash
# Run with work.sh command against an already built SDK: bash tests/strings/paired.sh BASE_SHA
set -euo pipefail
export PYTHONDONTWRITEBYTECODE=1
base=${1:?base commit SHA}
survey=051dcd1355d21b6bdd9ae0abc2a4e53aef08777a1943473d1ff383a65ac277e6
scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT
mkdir "$scratch/base"
git fetch --no-tags --depth=1 origin "$base" "$survey"
git archive "$base" | tar xf - -C "$scratch/base"
git archive "$survey" tests/survey-3 | tar xf - -C "$scratch"
case $(uname -sm) in
    'Linux x86_64')
        (cd "$scratch/base"; python3 tools/lab/quick.py; bash tools/quick-build.sh matrix)
        old=$scratch/base/target/velc; new=${SDK:?}
        before=$old/velc.o; after=$new/velc.o
        python3 tools/structure/moved.py objects "$old" "$new" velc ;;
    'Linux aarch64')
        (cd "$scratch/base"; tools/aarch64/check.sh "$scratch/old" "${REFS:?}" "${VERUS:?}" library)
        old=$scratch/old/sdk/lib; new=${SDK:?}/lib
        before=$scratch/old/objs/core.o; after=${WORK:?}/run/objs/core.o
        python3 tools/structure/moved.py objects "${before%/*}" "${after%/*}" ;;
    *) echo 'requires native Linux' >&2; exit 2 ;;
esac
size "$before" "$after"
sha256sum "$before" "$after"
for lib in "$old" "$new"; do python3 tests/archive/size.py "${MUSL:?}" "$lib"; done
export old
cd "$scratch/tests/survey-3"
python3 -u - <<'PY'
from itertools import permutations
from pathlib import Path
from statistics import median
import re
import sys

# Use the survey's compiler, link flags, timer and fixtures without running its two-way driver.
script = Path('run.py').resolve()
code, end, _ = script.read_text().partition('\nwith tempfile.TemporaryDirectory() as work:')
assert end and code.count("zip('vm', libs)") == 1
__file__ = str(script)
exec(compile(code.replace("zip('vm', libs)", "zip('vbm', libs)"), str(script), 'exec'))
libs.insert(1, Path(os.environ['old']))
source.write_text(source.read_text().replace('#include <string.h>', '#include <string.h>\n#include <strings.h>'))
extra = '''    static char buf[8193];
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
    RUN("strchrnul/miss8192",4096,p=strchrnul(buf,42),p==buf+8192);
    RUN("index/hit8192",4096,p=index(buf,98),p==buf+8001);
    RUN("strcspn/hit8192",4096,r=strcspn(buf,"b"),r==8001);
    RUN("strpbrk/hit8192",4096,p=strpbrk(buf,"b"),p==buf+8001);
    RUN("strcspn/short",65536,r=strcspn(buf+7998,"b"),r==3);
    RUN("strpbrk/short",65536,p=strpbrk(buf+7998,"b"),p==buf+8001);
    RUN("strcspn/multi8192",4096,r=strcspn(buf,"bc"),r==8001);
    RUN("strcspn/multi-short",65536,r=strcspn(buf+7998,"bc"),r==3);
    RUN("strspn/accept8192",4096,r=strspn(buf,"a"),r==8001);
    RUN("strspn/accept-short",65536,r=strspn(buf+7998,"a"),r==3);
    RUN("strspn/multi8192",4096,r=strspn(buf,"aA"),r==8001);
    RUN("strspn/multi-short",65536,r=strspn(buf+7998,"aA"),r==3);
    RUN("strcspn/general8192",4096,r=strcspn(buf,"bcd"),r==8001);
    RUN("strcspn/general-short",65536,r=strcspn(buf+7998,"bcd"),r==3);
    RUN("strspn/general8192",4096,r=strspn(buf,"aAZ"),r==8001);
    RUN("strspn/general-short",65536,r=strspn(buf+7998,"aAZ"),r==3);
    char *next;
    RUN("strsep/hit8192",4096,buf[8001]=98; next=buf; p=strsep(&next,"b"),p==buf && next==buf+8002 && !buf[8001]);
    RUN("strtok_r/hit8192",4096,buf[8001]=98; p=strtok_r(buf,"b",&next),p==buf && !buf[8001]);
    RUN("strtok/hit8192",4096,buf[8001]=98; p=strtok(buf,"b"),p==buf && !buf[8001]);
    buf[8001]=98;
    RUN("strcasestr/one",65536,p=strcasestr(buf+7998,"B"),p==buf+8001);
    RUN("strcasestr/two",65536,p=strcasestr(buf+7998,"AB"),p==buf+8000);
    RUN("strcasestr/four",65536,p=strcasestr(buf+7998,"ABCD"),p==buf+8000);
    RUN("strcasestr/miss",65536,p=strcasestr(buf+7998,"ABQZ"),!p);
    RUN("strcasestr/first",65536,p=strcasestr(buf+8000,"ABCDEFGH"),p==buf+8000);
    RUN("strcasestr/empty",65536,p=strcasestr(buf,""),p==buf);
    static char prose[4097], cat_dst[16500];
    for (int i=0;i<4096;i++) prose[i]="the Quick brown fox jumps over The lazy dog. "[i%45];
    RUN("strcasestr/prose-miss",512,p=strcasestr(prose,"The lazy cat"),!p);
    RUN("strcasestr/prose-one",512,p=strcasestr(prose,"9"),!p);
    RUN("strcasestr/prose-hit",16384,p=strcasestr(prose,"OVER the"),p==prose+26);
    static const int lens[]={0,3,8,15,16,31,64,250,1000,4000};
    for (int i=0;i<10;i++) for (int j=0;j<10;j++) if (i==j || i==2 || j==2) {
        size_t dl=lens[i], sl=lens[j]; const char *src=buf+8192-sl; memset(cat_dst,'x',dl);
        char label[40]; snprintf(label,sizeof label,"strlcat/%zu+%zu",dl,sl);
        RUN(label,8192,cat_dst[dl]=0; r=strlcat(cat_dst,src,sizeof cat_dst),r==dl+sl && !memcmp(cat_dst+dl,src,sl+1));
        snprintf(label,sizeof label,"strlcat/cut%zu+%zu",dl,sl);
        RUN(label,8192,cat_dst[dl]=0; r=strlcat(cat_dst,src,dl+sl/2+1),r==dl+sl && !cat_dst[dl+sl/2]);
    }
    memset(cat_dst,'x',16400);
    RUN("strlcat/full8",65536,r=strlcat(cat_dst,"ab",8),r==10);
    RUN("strlcat/full1000",16384,r=strlcat(cat_dst,buf+7192,1000),r==2000);
'''
marker = '    static wchar_t wide['
bench = source.read_text()
assert bench.count(marker) == 1
source.write_text(bench.replace(marker, extra + marker))
names = set(re.findall(r'extern "C" fn (\w+)', '\n'.join(p.read_text() for p in
            (root / 'base/crates/velc-string/src').glob('*.rs'))))
assert len(names) >= 60
with tempfile.TemporaryDirectory() as work:
    os.chdir(work)
    os.environ.update(TZ='UTC0', LC_ALL='C')
    Path('main.c').write_text('int main(void) { return 0; }\n')
    compile_pair('main.c')
    wanted = os.environ.get('PROBES', '').split()
    for name in [''] + (wanted or sorted(names)):
        if name:
            link(name)
        sizes = [sum(map(int, row.split()[:2])) for row in run('size', 'v', 'b', 'm').splitlines()[1:]]
        print('PROBE', name or 'empty', *sizes)
        if name in ('strlcat', 'strcasestr'):
            for e in 'vm':
                print('SYMS', name, e, run('sh', '-c', f"nm -S --size-sort {e} | grep -i ' t '"))
                if e == 'v':
                    print('DUMP', run('sh', '-c', f"objdump -d --no-show-raw-insn {e}"))
    if wanted:
        sys.exit()
    link()
    for exe in 'vbm':
        os.rename(exe, 'empty' + exe)
    compile_pair(source)
    Path('input').write_bytes(b'123456789012345\n' * 65536)
    Path('files').mkdir()
    for i in range(128):
        Path(f'files/x{i}').touch()
    os.sched_setaffinity(0, {max(os.sched_getaffinity(0))})
    checks = [run('./' + e) for e in 'vbm']
    assert checks[0] == checks[1] == checks[2]
    rows = checks[0].splitlines()
    assert sorted(row[6:] for row in rows if row.startswith('entry ')) == sorted(os.listdir('files') + ['.', '..'])
    cases = [row.split()[0] for row in rows if ' OK ' in row] + ['startup']
    samples = {case: {e: [] for e in 'vbm'} for case in cases}
    assert len(samples) == len(cases) > 218
    print('CHECKED', len(cases), arch, os.sched_getaffinity(0))
    for order in list(permutations('vbm')) * 6:
        for exe in order:
            samples['startup'][exe].append(startup(exe))
            for row in run('./' + exe, 'time').splitlines():
                case, ns, count = row.split()
                cost = int(ns) / int(count)
                assert cost > 0.4, (case, exe, 'check for a folded loop')
                samples[case][exe].append(cost)
    print('NS columns: case, new/base/musl medians, paired new/base (median, Q1, Q3), new/musl, base/musl')
    for case, data in samples.items():
        assert all(len(v) == 36 for v in data.values())
        ratios = sorted(v/b for v, b in zip(data['v'], data['b']))
        print('NS', case, *(f'{v:.4f}' for v in (
            *(median(data[e]) for e in 'vbm'), median(ratios), ratios[8], ratios[27],
            median(v/m for v, m in zip(data['v'], data['m'])),
            median(b/m for b, m in zip(data['b'], data['m'])))))
PY
