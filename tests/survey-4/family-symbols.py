"""Locate the exact named symbols retained by each above-threshold family."""
import csv
import os
from pathlib import Path
import sys
import tempfile

here = Path(__file__).resolve().parent
legacy = here.parent / 'survey-3' / 'run.py'
helpers, marker, _ = legacy.read_text().partition('with tempfile.TemporaryDirectory() as work:')
assert marker
ns = {'__file__': str(legacy)}
exec(compile(helpers, legacy, 'exec'), ns)
run, compile_pair, libs, arch = (ns[k] for k in ('run', 'compile_pair', 'libs', 'arch'))


def link(exe, lib, names):
    archive = next(lib / a for a in ('libc.a', 'libvelc.a') if (lib / a).exists())
    run('gcc', '-static', '-no-pie', '-nostdlib', '-Wl,--build-id=none', '-o', exe,
        lib / 'crt1.o', 'main.o', *('-Wl,--require-defined=' + name for name in names),
        '-Wl,--start-group', archive, '-lgcc', '-lgcc_eh', '-Wl,--end-group')
    result = {}
    seen = set()
    for row in reversed(run('nm', '-SC', '--size-sort', exe).splitlines()):
        p = row.split(None, 3)
        if len(p) == 4 and p[2] in 'TtWwRrDd' and p[0] not in seen:
            result[p[3]] = int(p[1], 16)
            seen.add(p[0])
    text, data = map(int, run('size', exe).splitlines()[1].split()[:2])
    return text + data, result


with Path(sys.argv[1]).open() as f:
    rows = [r for r in csv.DictReader(f, delimiter='\t') if r['arch'] == arch]
assert rows
with tempfile.TemporaryDirectory() as work:
    os.chdir(work)
    Path('main.c').write_text('int main(void) { return 0; }\n')
    compile_pair('main.c')
    empty = [link(exe, lib, ()) for exe, lib in zip('vm', libs)]
    for r in rows:
        names = [] if r['roots'] == '-' else r['roots'].split(',')
        linked = [link(exe, lib, names) for exe, lib in zip('vm', libs)]
        delta = linked[0][0] - linked[1][0]
        assert delta == int(r['delta_bytes']), (r['family'], delta, r['delta_bytes'])
        for exe, (_, symbols), (_, startup) in zip('vm', linked, empty):
            kept = [(b - startup.get(n, 0), n) for n, b in symbols.items() if b > startup.get(n, 0)]
            top = sorted(kept, reverse=True)[:8]
            print('FAMILY_SYMBOLS', r['survey'], r['family'], exe, delta, len(kept),
                  *(f'{n}:{b}' for b, n in top), sep='\t')
print('FAMILY_SYMBOLS_DONE', arch, len(rows))
