"""Run with the MUSL and SDK of tools/lab/work.sh command, on either native target."""
import os
from pathlib import Path
import statistics
import subprocess
import tempfile

source = Path(__file__).resolve().with_name('bench.c')
musl = Path(os.environ['MUSL']).resolve()
sdk = Path(os.environ['SDK']).resolve()
libs = [sdk / 'lib' if (sdk / 'lib/crt1.o').exists() else sdk, musl / 'lib']
cc = ['gcc', '-O2', '-fno-builtin', '-fno-pie', '-fno-stack-protector']


def run(*args):
    return subprocess.check_output(args, text=True, timeout=120)


def link(src, names=()):
    # Same object and archive selection as tests/archive/size.py.
    run(*cc, '-nostdinc', '-isystem', musl / 'include', '-c', src, '-o', 'main.o')
    for exe, lib in zip(('v', 'm'), libs):
        archive = next(lib / a for a in ('libc.a', 'libvelc.a') if (lib / a).exists())
        run('gcc', '-static', '-no-pie', '-nostdlib', '-Wl,--build-id=none', '-o', exe,
            lib / 'crt1.o', 'main.o', *['-Wl,-u,' + n for n in names],
            '-Wl,--start-group', archive, '-lgcc', '-lgcc_eh', '-Wl,--end-group')


def symbols(exe):
    seen = set()
    result = []
    for row in reversed(run('nm', '-SC', '--size-sort', exe).splitlines()):
        addr, size, kind, name = row.split(None, 3)
        if kind in 'TtWw' and addr not in seen:
            seen.add(addr)
            result.append(f'{name}:{int(size, 16)}')
    return ' '.join(result[:6])


with tempfile.TemporaryDirectory() as work:
    os.chdir(work)
    os.environ.update(TZ='UTC0', LC_ALL='C')
    Path('main.c').write_text('int main(void) { return 0; }\n')
    groups = ['', 'getc fgets fread getline fscanf', 'snprintf', 'strtol strtod',
              'memcpy memset memcmp strlen strcmp strchr strstr', 'qsort', 'bsearch',
              'exp log pow sin cos', 'clock_gettime localtime strftime mktime',
              'opendir readdir closedir', 'regcomp regexec regfree', 'mbrtowc']
    for group in groups:
        link('main.c', group.split())
        for exe in 'vm':
            run('./' + exe)
            print('SIZE', group or 'empty', exe, *run('size', exe).splitlines()[1].split()[:3],
                  symbols(exe), flush=True)
    link(source)
    # Avoid inline definitions and fortified builtins in the host headers.
    run(*cc, '-D__NO_INLINE__', '-U_FORTIFY_SOURCE', '-static', '-no-pie', source, '-lm', '-o', 'g')
    Path('input').write_bytes(b'123456789012345\n' * 65536)
    Path('files').mkdir()
    for i in range(128):
        Path(f'files/x{i}').touch()
    os.sched_setaffinity(0, {max(os.sched_getaffinity(0))})
    order = 'vmg'
    checks = [run('./' + exe) for exe in order]
    assert checks[0] == checks[1] == checks[2]
    rows = checks[0].splitlines()
    assert sorted(row[6:] for row in rows if row.startswith('entry ')) == sorted(os.listdir('files') + ['.', '..'])
    samples = {row.split()[0]: {e: [] for e in order} for row in rows if ' OK ' in row}
    assert len(samples) == 81
    print('\n'.join(row for row in rows if not row.startswith('entry ')))
    print('CHECKED', len(samples), os.uname().machine, os.confstr('CS_GNU_LIBC_VERSION'),
          'velc = musl = glibc before timing', flush=True)
    for i in range(12):
        print('ROUND', i + 1, order, flush=True)
        for exe in order:
            for row in run('./' + exe, 'time').splitlines():
                case, ns, count = row.split()
                cost = int(ns) / int(count)
                assert cost > 0.4, (case, exe, 'check for a folded loop')
                samples[case][exe].append(cost)
        order = order[1:] + order[:1]
    for case, data in samples.items():
        assert all(len(v) == 12 for v in data.values())
        print('NS', case, *('/'.join(f'{x:.5g}' for x in statistics.quantiles(v, method='inclusive'))
                           for v in data.values()))
