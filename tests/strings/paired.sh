#!/usr/bin/env bash
# Run with work.sh command against an already built SDK: bash tests/strings/paired.sh BASE_SHA
# PAIRED_LAYOUTS=1 diagnoses text alignment; the ordinary comparison is unpadded.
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

# Use the survey's compiler, link flags, timer and fixtures without running its two-way driver.
script = Path('run.py').resolve()
code, end, _ = script.read_text().partition('\nwith tempfile.TemporaryDirectory() as work:')
assert end and code.count("zip('vm', libs)") == 1 and code.count("lib / 'crt1.o', 'main.o',") == 1
__file__ = str(script)
layout = []
code = code.replace("zip('vm', libs)", "zip('vbm', libs)")
code = code.replace("lib / 'crt1.o', 'main.o',", "lib / 'crt1.o', *layout, 'main.o',")
exec(compile(code, str(script), 'exec'))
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
    char *next;
    RUN("strsep/hit8192",4096,buf[8001]=98; next=buf; p=strsep(&next,"b"),p==buf && next==buf+8002 && !buf[8001]);
    RUN("strtok_r/hit8192",4096,buf[8001]=98; p=strtok_r(buf,"b",&next),p==buf && !buf[8001]);
    RUN("strtok/hit8192",4096,buf[8001]=98; p=strtok(buf,"b"),p==buf && !buf[8001]);
    buf[8001]=98;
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
    for name in [''] + sorted(names):
        if name:
            link(name)
        sizes = [sum(map(int, row.split()[:2])) for row in run('size', 'v', 'b', 'm').splitlines()[1:]]
        print('PROBE', name or 'empty', *sizes)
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
    assert len(samples) == len(cases) == 212
    print('CHECKED', len(cases), arch, os.sched_getaffinity(0))
    sweep = os.environ.get('PAIRED_LAYOUTS') == '1'
    for block in range(6):
        pad = 16 * block
        if sweep:
            if pad:
                Path('layout.s').write_text(f'.text\n.space {pad}, 0x90\n.section .note.GNU-stack,"",%progbits\n')
                run('gcc', '-c', 'layout.s', '-o', 'layout.o')
                layout[:] = ['layout.o']
                link()
                assert [run('./' + e) for e in 'vbm'] == checks
            for exe in 'vb':
                for line in run('nm', '-an', exe).splitlines():
                    if re.search(r'(scan_set\S*| (strcspn|strspn|wcrtomb|strtol|strstr))$', line):
                        print('ADDR', pad, exe, line)
        for order in permutations('vbm'):
            for exe in order:
                samples['startup'][exe].append(startup(exe))
                for row in run('./' + exe, 'time').splitlines():
                    case, ns, count = row.split()
                    cost = int(ns) / int(count)
                    assert cost > 0.4, (case, exe, 'check for a folded loop')
                    samples[case][exe].append(cost)
        if sweep:
            for case, data in samples.items():
                print('LAYOUT', pad, case, f"{median(v/b for v,b in zip(data['v'][-6:], data['b'][-6:])):.4f}")
    print('NS columns: case, new/base/musl medians, paired new/base (median, Q1, Q3), new/musl, base/musl')
    for case, data in samples.items():
        assert all(len(v) == 36 for v in data.values())
        ratios = sorted(v/b for v, b in zip(data['v'], data['b']))
        print('NS', case, *(f'{v:.4f}' for v in (
            *(median(data[e]) for e in 'vbm'), median(ratios), ratios[8], ratios[27],
            median(v/m for v, m in zip(data['v'], data['m'])),
            median(b/m for b, m in zip(data['b'], data['m'])))))
PY
