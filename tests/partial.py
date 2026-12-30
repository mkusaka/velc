#!/usr/bin/env python3
"""Suggest providers after the caller has rejected a partial link."""
import pathlib
import re
import subprocess
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1] / 'verification'))
import components

objects = pathlib.Path(sys.argv[1])
errors = sys.stdin.read()
if sys.argv[2:] == ['--relocations']:
    # Protocol expects exactly one live undefined symbol.
    print('expected only strlen, got:', errors.strip(), file=sys.stderr)
    missing = set(errors.split()) - {'strlen'}
else:
    sys.stderr.write(errors)
    missing = set(re.findall(r"undefined reference to [`'‘]([^'’]+)['’]", errors))

names = {row[3] for row in components.RELEASE.values()} | {'core.o'}
units = [objects / name for name in sorted(names) if (objects / name).is_file()]
if missing and units:
    symbols = subprocess.check_output(['nm', '-A', '-g', '--defined-only', *units], text=True)
    for line in symbols.splitlines():
        unit, _, entry = line.partition(':')
        fields = entry.split()
        if fields and fields[-1] in missing:
            print(f'undefined {fields[-1]}: add {pathlib.Path(unit).name} to the partial link', file=sys.stderr)
