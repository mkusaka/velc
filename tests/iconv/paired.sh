set -euo pipefail
export PAIR=$(mktemp -d) MODE=default
summarize() {
    code=$?
    trap - EXIT
    exec 1>&3 2>&3
    python3 - "$PAIR/log" "$code" <<'REPORT'
import pathlib,sys
text=pathlib.Path(sys.argv[1]).read_text(errors='replace')
print(text)
lines=text.splitlines()
summary=[s for s in lines if s.startswith(('crypt\t','crypt_r\t','encrypt\t','setkey\t','dirname\t','regexec\t','realpath\t','NS iconv ','NS dirname ','NS realpath ','NS regexec ','NS crypt ','CHECKED','LAYOUT-LOG','smoke matches','CODEGEN','SURVEY SIZE')) or 'text+data:' in s or s.endswith(('crypt.o','iconv.o','regex.o',' iconv','::convert'))]
summary+=[s for s in lines if s.startswith(('+crates/velc-iconv/', '-crates/velc-iconv/', 'NS sin ', 'NS log2 ', 'NS getenv ', 'NS fgets ', 'NS localtime ', 'NS clock_gettime ', 'NS rwlock-w '))]
if sys.argv[2]!='0': summary+=['command failed, status '+sys.argv[2]]+[s for s in lines if ' exit 1,' in s or 'out of date' in s or s.startswith('error:')]
compact=[]
for s in lines:
    if s=='PAIR musl': break
    if s=='PAIR control': compact.append('CONTROL'); continue
    bits=s.split()
    if s.startswith('NS ') and len(bits)==18:
        values=[float(v)/float(m) for v,m in (b.split('/') for b in bits[6:])]
        compact.append('%s %.3f %.3f %.4f %d/12'%(bits[1],float(bits[2]),float(bits[3]),float(bits[4]),sum(r>1 for r in values)))
for i,group in enumerate(('\n'.join(summary), '\n'.join(compact))):
    for n in range(0,min(len(group),16500),3300):
        msg=group[n:n+3300].replace('%','%25').replace('\r','%0D').replace('\n','%0A')
        print(f'::notice title=result {i}-{n//3300}::{msg}')
REPORT
    exit "$code"
}
exec 3>&1 >"$PAIR/log" 2>&1
trap summarize EXIT
cat >"$PAIR/order-test.py" <<'PY'
from pathlib import Path
import shutil, subprocess, sys
sys.path.insert(0, 'tools')
from archive_check import EXEC, Elf, members

root = Path(sys.argv[1])
for which in ('old', 'new'):
    src = root / which
    dst = root / 'ordered' / which
    shutil.copytree(src, dst)
    lib = next(p for p in (dst / 'libc.a', dst / 'libvelc.a') if p.is_file())
    rows, symbols = members(lib.read_bytes())
    units = ('crypt-', 'iconv-', 'regex-')
    names = [n for n, data in rows if n.startswith(units) and any(s.flags & EXEC and s.size for s in Elf(data,n).sections)]
    assert all(any(n.startswith(prefix) for n in names) for prefix in units)
    objects = dst / 'objects'
    objects.mkdir()
    order = [n for n, _ in rows if n not in names] + names
    for n, data in rows:
        assert Path(n).name == n
        (objects / n).write_bytes(data)
    (objects / 'names').write_text(''.join(n + '\n' for n in order))
    lib.unlink()
    subprocess.run(['ar', 'crsD', lib, '@names'], cwd=objects, check=True)
    actual, index = members(lib.read_bytes())
    assert sorted(actual) == sorted(rows) and index == symbols
    assert [n for n, _ in actual[-len(names):]] == names
    print('CHECKED archive', which, len(rows), 'identical members and symbol index, moved', len(names))
shutil.copytree(root / 'new', root / 'delta' / 'old')
shutil.copytree(root / 'ordered' / 'new', root / 'delta' / 'new')
PY
mkdir "$PAIR/new" "$PAIR/old"
git fetch --no-tags --depth=1 origin 051dcd1355d21b6bdd9ae0abc2a4e53aef08777a1943473d1ff383a65ac277e6
git archive 051dcd1355d21b6bdd9ae0abc2a4e53aef08777a1943473d1ff383a65ac277e6 tests/survey-3/bench.c tests/survey-3/run.py | tar xf - -C "$PAIR"
git fetch --no-tags --depth=1 origin ac7869c7e740e1eaa2cb4455dc9478c62393be84fa13cf92d77c03a8277ed77c
git archive ac7869c7e740e1eaa2cb4455dc9478c62393be84fa13cf92d77c03a8277ed77c tests/slice-survey/bench.c tests/slice-survey/run.py | tar xf - -C "$PAIR"
cat >"$PAIR/tests/survey-3/pair.py" <<'PY'
"""Native work.sh command: python3 -u tests/survey-3/run.py (from ac7869c7)."""
import csv
import os
from pathlib import Path
from statistics import median
import subprocess
import tempfile
from time import perf_counter_ns

source = Path(__file__).resolve().with_name('bench.c')
root = source.parents[2]
musl = Path(os.environ['MUSL']).resolve()
sdk = Path(os.environ['SDK']).resolve()
libs = [sdk / 'lib' if (sdk / 'lib/crt1.o').exists() else sdk, musl / 'lib' if os.getenv('REFERENCE')=='musl' else sdk.parent / 'old']
cc = ['gcc', '-O2', '-fno-builtin', '-fno-pie', '-fno-stack-protector']
arch = os.uname().machine


def run(*args):
    return subprocess.check_output(args, text=True, timeout=120)


def compile_pair(src):
    run(*cc, '-nostdinc', '-isystem', musl / 'include', '-c', src, '-o', 'main.o')
    link()


def link(name=''):
    for exe, lib in zip('vm', libs):
        archive = next(lib / a for a in ('libc.a', 'libvelc.a') if (lib / a).exists())
        run('gcc', '-static', '-no-pie', '-nostdlib', '-Wl,--build-id=none', '-o', exe,
            lib / 'crt1.o', 'main.o', *(['-Wl,--require-defined=' + name] if name else []),
            '-Wl,--start-group', archive, '-lgcc', '-lgcc_eh', '-Wl,--end-group')


def startup(exe):
    start = perf_counter_ns()
    for _ in range(64):
        pid = os.posix_spawn('./empty'+exe, ['empty'], os.environ)
        assert os.waitpid(pid, 0) == (pid, 0)
    return (perf_counter_ns() - start) / 64


def timing():
    compile_pair('main.c')
    for exe in 'vm':
        os.rename(exe, 'empty'+exe)
    compile_pair(source)
    Path('input').write_bytes(b'123456789012345\n' * 65536)
    Path('files').mkdir()
    for i in range(128):
        Path(f'files/x{i}').touch()
    os.sched_setaffinity(0, {max(os.sched_getaffinity(0))})
    order = 'mv'
    checks = [run('./' + exe) for exe in order]
    assert checks[0] == checks[1], set(checks[0].splitlines()) ^ set(checks[1].splitlines())
    rows = checks[0].splitlines()
    assert sorted(row[6:] for row in rows if row.startswith('entry ')) == sorted(os.listdir('files') + ['.', '..'])
    cases = [row.split()[0] for row in rows if ' OK ' in row] + ['startup']
    samples = {case: {e: [] for e in order} for case in cases}
    assert len(samples) == len(cases) and len(cases) > 180
    print('CHECKED', len(samples), arch, os.sched_getaffinity(0))
    for i in range(12):
        print('ROUND', i + 1, order)
        for exe in order:
            samples['startup'][exe].append(startup(exe))
            for row in run('./' + exe, 'time').splitlines():
                case, ns, count = row.split()
                cost = int(ns) / int(count)
                assert cost > 0.4, (case, exe, 'check for a folded loop')
                samples[case][exe].append(cost)
        order = order[::-1]
    slow = []
    for case, data in samples.items():
        assert all(len(t) == 12 for t in data.values())
        pairs = list(zip(data['v'], data['m']))
        ratio = median(v/m for v, m in pairs)
        delta = median(v-m for v, m in pairs)
        print('NS', case, median(data['v']), median(data['m']), ratio, delta,
              *(f'{v:.4f}/{m:.4f}' for v, m in pairs))
        if ratio > 1.1 and delta > 1:
            slow.append((ratio, case, delta))
    for row in sorted(slow, reverse=True):
        print('SLOW', *row)

with tempfile.TemporaryDirectory() as work:
    os.chdir(work)
    os.environ.update(TZ='UTC0', LC_ALL='C')
    Path('main.c').write_text('int main(void) { return 0; }\n')
    timing()
    for exe in 'vm':
        print('SURVEY SIZE',run('size',exe))
        print('SYMBOLS',exe,*[row for row in run('nm','-SC','--size-sort',exe).splitlines() if row.endswith((' iconv',' __crypt_des',' crypt',' dirname',' realpath',' regexec',' log2',' sin',' fgets',' getenv',' strtol','velc_intparse::convert::<true>'))])
        for sym in ['fma','rand','wcsstr','getenv','log2']:
            if sym in ('fma','rand','wcsstr','getenv','log2'):
                import hashlib
                insns=run('objdump','-d','--disassemble='+sym,exe).partition('<'+sym+'>:')[2].splitlines()
                print('LAYOUT-LOG',sym,exe,insns[1].split(':')[0].strip() if len(insns)>1 else '-',len(insns),hashlib.sha256(''.join(line.split('\t')[1] for line in insns if '\t' in line).encode()).hexdigest()[:12])
            print('LAYOUT',exe,sym,run('objdump','-dC','--disassemble='+sym,exe))
        for row in run('nm','-SC','--size-sort',exe).splitlines():
            if row.endswith((' __crypt_des','::des::cipher','::des::schedule','::des::hash',' do_des',' __do_des',' __des_setkey')):
                at,n=(int(x,16) for x in row.split()[:2]); asm=run('objdump','-dC','--start-address='+str(at),'--stop-address='+str(at+n),exe)
                print('DES',exe,row,asm)
                if row.endswith('::des::cipher') and 'b.ne' in asm:
                    import collections
                    body=[l.split() for l in asm.splitlines() if len(l.split())>=3 and l.split()[0].endswith(':')]
                    for j,line in enumerate(body):
                        if line[2]!='b.ne': continue
                        loop=body[next((k for k,b in enumerate(body) if b[0]==line[3]+':'),j):j+1]
                        if len(loop)>30:
                            print('CODEGEN round',exe,len(loop),collections.Counter(b[2] for b in loop)); break
                if row.endswith(('::des::cipher',' __do_des')):
                    print('CODEGEN',exe,row,'bytes',n,'vector refs',sum(any(t in l for t in ('%xmm','%ymm','ld1\t','ushl\t','fmov\t')) for l in asm.splitlines()))

PY
capture='lib=$SDK; obj=$SDK; if [[ -e $SDK/lib/crt1.o ]]; then lib=$SDK/lib; obj=$WORK/run/objs; fi
cp "$lib/crt1.o" "$DEST/"
if [[ -e $lib/libc.a ]]; then cp "$lib/libc.a" "$DEST/"; else cp "$lib/libvelc.a" "$DEST/"; fi
cp "$obj/crypt.o" "$DEST/"
python3 tests/archive/size.py "$MUSL" "$DEST"
size "$DEST/crypt.o" "$obj/regex.o" "$obj/iconv.o"
python3 verification/entries.py "$(uname -m)" --print "$DEST/crypt.o"
gcc -O2 -fno-builtin -fno-pie -fno-stack-protector -nostdinc -isystem "$MUSL/include" -c tests/aarch64/gaps/crypt.c -o "$DEST/smoke.o"
for dir in "$DEST" "$MUSL/lib"; do
 archive=$dir/libc.a; if [[ ! -e $archive ]]; then archive=$dir/libvelc.a; fi
 gcc -static -no-pie -nostdlib -o "$DEST/smoke" "$dir/crt1.o" "$DEST/smoke.o" -Wl,--start-group "$archive" -lgcc -lgcc_eh -Wl,--end-group
 status=0; "$DEST/smoke" > "$DEST/$(basename "$dir").out" || status=$?; test "$status" = 0
done
cmp "$DEST/$(basename "$DEST").out" "$DEST/lib.out"; echo "smoke matches musl: $DEST"
nm -SC --size-sort "$DEST/crypt.o" | tail -n 50
objdump -drC --disassemble=__crypt_des "$DEST/crypt.o"
'
first=$capture
if [[ $(uname -m) == aarch64 && crypt == iconv ]]; then
first+='python3 tests/fuzz/run.py table iconv --musl "$MUSL" --velc "$SDK/lib" --verus "$VERUS" --work "$PAIR/coverage"
git diff -- docs/porting/checks/fuzz.tsv
'
fi
if [[ $(uname -m) == x86_64 ]]; then
 source tools/env.sh
 export MUSL=$MUSL_PREFIX SDK=$PWD/target/velc
fi
DEST=$PAIR/new bash -euo pipefail -c "$first"
git fetch --no-tags --depth=1 origin 3622e269ad269c0a35127ad89a9053a71f909a7da8a3d9b64b5cba8dd48d998a
mkdir "$PAIR/base"
git archive 3622e269ad269c0a35127ad89a9053a71f909a7da8a3d9b64b5cba8dd48d998a | tar xf - -C "$PAIR/base"
git fetch --no-tags --depth=1 origin 45ed4dd91f271b5ff9c141509ca9377dd0e77946b1aa6f742a74e2907c26a082
git archive 45ed4dd91f271b5ff9c141509ca9377dd0e77946b1aa6f742a74e2907c26a082 crates/velc-crypt/src/des.rs crates/velc-crypt/src/des_tables.rs crates/velc-iconv/src/standalone.rs crates/velc-regex/src/bounds.rs crates/velc-regex/src/parallel.rs | tar xf - -C "$PAIR/base"
cd "$PAIR/base"
capture+='export SDK=$PAIR/new
python3 -u "$PAIR/tests/slice-survey/run.py"
python3 "$PAIR/order-test.py" "$PAIR"
echo PAIR base
python3 -u "$PAIR/tests/survey-3/pair.py"
echo PAIR control
SDK=$PAIR/old python3 -u "$PAIR/tests/survey-3/pair.py"
echo PAIR musl
REFERENCE=musl python3 -u "$PAIR/tests/survey-3/pair.py"
echo PAIR ordered
SDK=$PAIR/ordered/new python3 -u "$PAIR/tests/survey-3/pair.py"
echo PAIR delta
SDK=$PAIR/delta/new python3 -u "$PAIR/tests/survey-3/pair.py"
'
if [[ $(uname -m) == aarch64 ]]; then
 mkdir -p "$PAIR/old-build/run"
 tools/aarch64/check.sh "$PAIR/old-build/run" "$REFS" "$VERUS" library
 export WORK=$PAIR/old-build SDK=$PAIR/old-build/run/sdk
else
 python3 tools/lab/quick.py
 bash tools/quick-build.sh default
 export SDK=$PWD/target/velc
fi
DEST=$PAIR/old bash -euo pipefail -c "$capture"
