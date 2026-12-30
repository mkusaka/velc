#!/usr/bin/env python3
"""Report omitted providers without adding unrelated objects to an isolated link."""
import pathlib
import re
import subprocess
import sys

objects = pathlib.Path(sys.argv[1])
if len(sys.argv) > 2:
    link = subprocess.run(sys.argv[2:], stderr=subprocess.PIPE, text=True)
    if not link.returncode:
        sys.stderr.write(link.stderr)
        sys.exit(0)
    missing = set(re.findall(r"undefined reference to [`'‘]([^'’]+)['’]", link.stderr))
else:
    # A relocatable link reports missing definitions only in its live relocations.
    missing = set(sys.stdin.read().split())
    print('expected only strlen, got:', *sorted(missing), file=sys.stderr)
    missing.discard('strlen')

if missing:
    sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1] / 'verification'))
    import components

    names = {row[3] for row in components.RELEASE.values()} | {'core.o'}
    units = [objects / name for name in sorted(names) if (objects / name).is_file()]
    if units:
        symbols = subprocess.run(['nm', '-A', '-g', '--defined-only', *units], text=True, stdout=subprocess.PIPE)
        for line in symbols.stdout.splitlines():
            unit, _, entry = line.partition(':')
            fields = entry.split()
            if fields and fields[-1] in missing:
                print(f'undefined {fields[-1]}: add {pathlib.Path(unit).name} to the partial link', file=sys.stderr)
if len(sys.argv) > 2:
    sys.stderr.write(link.stderr)
sys.exit(1)
