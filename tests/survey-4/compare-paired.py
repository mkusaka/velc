"""Re-run all three survey drivers in paired order with old, A/A, new, musl."""
import os
from pathlib import Path
from statistics import quantiles
import subprocess
import sys
import tempfile
from time import perf_counter_ns

old, new, musl = [Path(x).resolve() for x in sys.argv[1:]]
root = Path.cwd()
libs = [old, old, new, musl / 'lib']
arch = os.uname().machine
cpu = max(os.sched_getaffinity(0))
os.sched_setaffinity(0, {cpu})
os.environ.update(LC_ALL='C', TZ='UTC0')
cc = ['gcc', '-O2', '-fno-builtin', '-fno-pie', '-fno-stack-protector']


def run(*args):
    return subprocess.check_output(args, text=True, timeout=240)


def bind(source, names, pad, roots=()):
    run(*cc, '-nostdinc', '-isystem', musl / 'include', '-c', source, '-o', 'main.o')
    for i, (exe, lib) in enumerate(zip(names, libs)):
        archive = next(lib / a for a in ('libc.a', 'libvelc.a') if (lib / a).exists())
        run('gcc', '-static', '-no-pie', '-nostdlib', '-Wl,--build-id=none', f'-Wl,-Map={exe}.map', '-o', exe,
            lib / 'crt1.o', 'main.o', *(pad[i] if isinstance(pad, tuple) else pad), *('-Wl,--require-defined='+n for n in roots),
            '-Wl,--start-group', archive, '-lgcc', '-lgcc_eh', '-Wl,--end-group')
        assert f'LOAD {archive}' in Path(exe + '.map').read_text()
        ph = run('readelf', '-lW', exe)
        assert 'INTERP' not in ph and 'DYNAMIC' not in ph
    assert Path(names[0]).read_bytes() == Path(names[1]).read_bytes()


def startup(exe):
    start = perf_counter_ns()
    for _ in range(64):
        pid = os.posix_spawn('./empty' + exe, ['empty'], os.environ)
        assert os.waitpid(pid, 0) == (pid, 0)
    return (perf_counter_ns() - start) / 64


def timing(label, source, count, expand=False, start=False, padding=0, legacy_extra=0):
    original = Path.cwd()
    with tempfile.TemporaryDirectory() as tmp:
        os.chdir(tmp)
        try:
            names = 'abcm'
            Path('empty.c').write_text('int main(void) { return 0; }\n')
            def make_pad(amount):
                if not amount:
                    return []
                Path('pad.S').write_text(f'.text\n.space {amount}\n.section .note.GNU-stack,""\n')
                obj = f'pad{amount}.o'
                run('gcc', '-c', 'pad.S', '-o', obj)
                return [obj]
            pad = make_pad(padding)
            if legacy_extra:
                legacy = make_pad(padding + legacy_extra)
                pad = (legacy, legacy, pad, pad)
            if start:
                bind('empty.c', ['empty' + x for x in names], pad)
            bind(source, names, pad)
            print('AB_ELF', label, *[l.strip() for l in run('size', *names).splitlines()[1:]], sep='\t')
            if label.startswith('control-pad'):
                print('AB_CONTROL_EQUAL', label, Path('a').read_bytes() == Path('c').read_bytes())
            if label.startswith('survey-3'):
                for exe in names:
                    for line in run('nm', '-nSC', exe).splitlines():
                        symbol = line.split(None, 3)
                        if len(symbol) == 4 and (symbol[3] in ('strtol', 'wcsstr', 'pow', 'snprintf', 'vsnprintf') or
                                any(s in symbol[3] for s in ('first_short', 'intparse::convert', 'velc_stdio::stdio::render'))):
                            print('AB_SYM', label, exe, line)
            Path('input').write_bytes(b'123456789012345\n' * 65536)
            Path('files').mkdir()
            for i in range(64 if expand else 128):
                Path(f'files/x{i:02}.c' if expand else f'files/x{i}').touch()
            checks = [run('./' + exe).splitlines() for exe in names]
            assert checks.count(checks[0]) == 4
            rows = checks[0]
            if not expand:
                actual = sorted(r[6:] for r in rows if r.startswith('entry '))
                assert actual == sorted(os.listdir('files') + ['.', '..'])
            cases = rows if expand else [r.split()[0] for r in rows if ' OK ' in r]
            if start:
                cases = cases + ['startup']
            assert len(set(cases)) == len(cases) == count
            samples = {key: {e: [] for e in names} for key in cases}
            print('AB_CHECKED', arch, cpu, label, len(cases))
            for i in range(12):
                # Balanced rotations of the four binaries (including the byte-identical A/A).
                order = ''.join(names[(i + j) % 4] for j in (0, 1, 3, 2))
                print('AB_ROUND', label, i + 1, order)
                for exe in order:
                    if start:
                        samples['startup'][exe].append(startup(exe))
                    for line in run('./' + exe, 'time').splitlines():
                        name, ns, calls = line.split()
                        cost = int(ns)/int(calls)
                        assert cost > .4
                        samples[name][exe].append(cost)
            for name, rows in samples.items():
                assert all(len(d) == 12 for d in rows.values())
                pairs = list(zip(*(rows[e] for e in names)))
                print('AB_NS', label, name,
                      *('/'.join(f'{x:.6f}' for x in pair) for pair in pairs))
        finally:
            os.chdir(original)


def focused():
    original = Path.cwd()
    with tempfile.TemporaryDirectory() as tmp:
        os.chdir(tmp)
        try:
            names = 'abcm'
            Path('empty.c').write_text('int main(void) { return 0; }\n')
            for symbol in ('wcsstr', 'wcswcs', 'strtol'):
                bind('empty.c', names, [], [symbol])
                print('AB_ELF', symbol, *[l.strip() for l in run('size', *names).splitlines()[1:]], sep='\t')
            bind(root / 'benches/wcsstr-short/matrix.c', names, [])
            for mode in range(10):
                pairs = []
                for i in range(12):
                    order = ''.join(names[(i + j) % 4] for j in (0, 1, 3, 2))
                    four = {exe: tuple(map(int, run('./'+exe, str(mode)).split())) for exe in order}
                    assert len({row[1:] for row in four.values()}) == 1, (mode, four)
                    pairs.append('/'.join(f'{four[exe][0]/four[exe][1]:.6f}' for exe in names))
                print('AB_NS', 'wcsstr-short', f'wcsstr/shape{mode}', *pairs)
        finally:
            os.chdir(original)


if __name__ == '__main__':
    print('AB_MACHINE', arch, cpu)
    if os.environ.get('WIDE_SHAPES') == '1':
        focused()
        timing('wide-shapes', root / 'tests/survey-4/wide-shapes.c', 178, expand=True)
        if os.environ.get('WIDE_ALT_LAYOUT') == '1':
            timing('wide-shapes-pad112', root / 'tests/survey-4/wide-shapes.c', 178, expand=True, padding=112)
    elif os.environ.get('COMPARE_LAYOUT') == '1':
        assert arch == 'aarch64'
        for pad in (0, 112):
            timing(f'survey-3-matched{pad}', root / 'tests/survey-3/bench.c', 188, start=True,
                   padding=pad, legacy_extra=112)
    else:
        focused()
        timing('slice-survey', root / 'tests/slice-survey/bench.c', 81)
        timing('survey-3', root / 'tests/survey-3/bench.c', 188, start=True)
        timing('survey-4', root / 'tests/survey-4/expanded.c', 70, expand=True)
        for pad in (96, 112):
            timing(f'survey-3-pad{pad}', root / 'tests/survey-3/bench.c', 188, start=True, padding=pad)
