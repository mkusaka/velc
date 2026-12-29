"""Opt-in integration from the repository root, with no persistent Git config.

python3 tools/ledger/merge.py BRANCH
Resolve source and policy conflicts. Check entries against both target builds.
Regenerate ledger.py, verification/contracts.py and verification/proof_map.py
(in that order, with python3), stage results and run their --check modes.
Review the full staged diff against BOTH parents before committing. Never use
this for an unattended merge: the merger deliberately invalidates reports.
"""
import subprocess
import sys
import tempfile
from pathlib import Path

REPORTS = ('trust-ledger.tsv', 'trust-summary.md', 'contracts.tsv',
           'proof-map.tsv', 'proof-summary.md')
HEADER = 'function\tarch\tunit\tkind\tnames of the place\tcode names'


def rows(text):
    header, *lines = text.splitlines()
    if header != HEADER:
        raise ValueError('unexpected entries header')
    result = {}
    for line in lines:
        name, arch, unit, kind, names, code = line.split('\t')
        key = name, arch
        if not all((name, arch, unit, kind, names, code)) or key in result:
            raise ValueError(f'invalid or duplicate entry: {key}')
        result[key] = line
    return result


def combine(base, left, right):
    merged = []
    for key in base.keys() | left.keys() | right.keys():
        old, a, b = base.get(key), left.get(key), right.get(key)
        if a != b and old not in (a, b):
            raise ValueError(f'conflicting entry: {key}')
        value = b if a == old else a
        if value is not None:
            merged.append(value)
    return '\n'.join([HEADER, *sorted(merged)]) + '\n'


def git(*args):
    with tempfile.NamedTemporaryFile(mode='w') as attrs:
        for name in REPORTS:
            print(f'docs/porting/{name} merge=regenerate', file=attrs)
        print('docs/porting/entries.tsv merge=entries', file=attrs)
        attrs.flush()
        return subprocess.run(['git', '-c', f'core.attributesFile={attrs.name}',
                               '-c', 'merge.regenerate.driver=echo REGENERATE > %A',
                               '-c', 'merge.entries.driver=python3 tools/ledger/merge.py --driver %O %A %B',
                               *args], stdout=subprocess.PIPE, text=True)


if __name__ == '__main__':
    if len(sys.argv) == 5 and sys.argv[1] == '--driver':
        try:
            text = combine(*(rows(Path(p).read_text()) for p in sys.argv[2:]))
        except ValueError as error:
            sys.exit(str(error))
        Path(sys.argv[3]).write_text(text)
    elif len(sys.argv) == 2 and not sys.argv[1].startswith('-'):
        result = git('merge', '--no-commit', '--no-ff', sys.argv[1])
        print(result.stdout, __doc__)
        sys.exit(result.returncode)
    else:
        sys.exit(__doc__)
