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
libs = [sdk / 'lib' if (sdk / 'lib/crt1.o').exists() else sdk, musl / 'lib']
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
    order = 'vm'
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
    aliases = dict(int='snprintf', str='snprintf', dbl='snprintf', mutex='pthread_mutex_lock pthread_mutex_unlock',
                   sem='sem_wait sem_post', rwlock='pthread_rwlock_rdlock pthread_rwlock_wrlock pthread_rwlock_unlock',
                   cond='pthread_cond_signal pthread_cond_broadcast', create='pthread_create pthread_join', startup='_start')
    seen = set()
    for _, case, _ in sorted(slow, reverse=True)[:15]:
        key = case.split('/')[0].split('-')[0]
        for name in aliases.get(key, key).split():
            if name in seen:
                continue
            seen.add(name)
            for exe in 'vm':
                binary = 'empty'+exe if key == 'startup' else exe
                syms = [line.split() for line in run('nm', '-n', binary).splitlines()]
                addr = next((int(r[0], 16) for r in syms if len(r)==3 and r[2]==name), None)
                if addr is not None:
                    print('ASM', case, exe, name, run('objdump', '-dC', '--no-show-raw-insn',
                          '--start-address='+str(addr), '--stop-address='+str(addr+384), binary))


def sizes():
    compile_pair('main.c')
    with (root/'docs/porting/proof-map.tsv').open() as f:
        names = {r['function'] for r in csv.DictReader(f, delimiter='\t') if r['arch'] == arch}
    static = set((root/'abi/musl/static.txt').read_text().split())
    assert static <= names
    for lib in libs:
        archive = next(lib / a for a in ('libc.a', 'libvelc.a') if (lib / a).exists())
        exports = {line.split()[-1] for line in run('nm', '-g', '--defined-only', archive).splitlines()
                   if len(line.split()) >= 3}
        print('ABSENT', archive.name, *sorted(names-exports))
        static &= exports
    print('NOT_STATIC', *sorted(names-static))
    ranking = []
    for name in [''] + sorted(static):
        link(name)
        totals = []
        for row in run('size', 'v', 'm').splitlines()[1:]:
            text, data = map(int, row.split()[:2])
            totals.append(text+data)
        delta = totals[0]-totals[1]
        print('SIZE', name or 'empty', *totals, delta)
        if name:
            ranking.append((delta, name))
    for delta, name in sorted(ranking, reverse=True)[:20]:
        link(name)
        for exe in 'vm':
            seen = set()
            symbols = []
            for row in reversed(run('nm', '-SC', '--size-sort', exe).splitlines()):
                addr, size, kind, symbol = row.split(None, 3)
                if kind in 'TtWwRrDd' and addr not in seen:
                    seen.add(addr)
                    symbols.append(f'{symbol}:{int(size, 16)}')
            print('TOP', name, delta, exe, *symbols[:12])
    print('LINKED', len(ranking), arch)


with tempfile.TemporaryDirectory() as work:
    os.chdir(work)
    os.environ.update(TZ='UTC0', LC_ALL='C')
    Path('main.c').write_text('int main(void) { return 0; }\n')
    try:
        timing()
    finally:
        sizes()
