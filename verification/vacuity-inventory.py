#!/usr/bin/env python3
"""Compare the on-demand vacuity suite's named coverage with the proof map."""
import csv
from pathlib import Path
import runpy
import sys

HERE = Path(__file__).resolve().parent
sys.dont_write_bytecode = True
sys.path[:0] = [str(HERE), str(HERE / 'asm')]


def checked(expected, fixtures):
    if not expected or expected != fixtures:
        raise ValueError(f'missing {sorted(expected - fixtures)}, extra {sorted(fixtures - expected)}')


def main():
    caller = runpy.run_path(str(HERE / 'vacuity-callers.py'))
    thread = runpy.run_path(str(HERE / 'vacuity-pthread.py'))
    ctype = runpy.run_path(str(HERE / 'vacuity.py'))
    ctype_aliases = runpy.run_path(str(HERE / 'asm/ctype_aliases.py'))
    aliases = runpy.run_path(str(HERE / 'asm/wctype_aliases.py'))
    common = {name for group in ('string_groups', 'scalars', 'dispositions', 'catalog', 'latest')
              for _, _, _, _, entries in caller[group]() for name in entries}
    common.update(name for group in ('cases', 'spawn_cases') for name, *_ in thread[group]())
    common.update(m[1] for m in ctype['ENTRY'].finditer(ctype['CTYPE'].read_text()))
    common.remove('__velc_equal')  # The private body has two names in the public inventory.
    common.update((*ctype_aliases['NAMES'], *aliases['WIDE'], *aliases['LEGACY']))
    with (HERE.parent / 'docs/porting/proof-map.tsv').open() as f:
        rows = list(csv.DictReader(f, delimiter='\t'))
    for arch in ('x86_64', 'aarch64'):
        fixtures = common | {name for _, _, _, _, entries in caller['gaps'](arch) for name in entries}
        if arch == 'x86_64':
            fixtures.add('pthread_spin_unlock')
        expected = {r['function'] for r in rows if r['arch'] == arch and
                    any(r[k] == 'proven by Verus' for k in ('safety', 'result', 'termination'))}
        checked(expected, fixtures)
        try:
            checked(expected, (fixtures - {'a64l'}) | {'vacuity_unlisted'})
        except ValueError as error:
            if str(error) != "missing ['a64l'], extra ['vacuity_unlisted']":
                raise
        else:
            raise SystemExit('vacuity inventory admitted a missing and an extra fixture')
        print(f'{arch}: {len(expected)} names match; missing and extra fixture refused')


if __name__ == '__main__':
    main()
