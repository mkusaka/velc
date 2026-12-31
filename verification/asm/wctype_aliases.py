#!/usr/bin/env python3
"""Check the two wide locale lookup aliases of audited Rust bodies."""
import argparse
from collections import defaultdict
import os
from pathlib import Path
import subprocess
import time

PAIRS = {'wctype_l': '__wctype_l', 'wctrans_l': '__wctrans_l'}
NAMES = set(PAIRS) | set(PAIRS.values())


def read_symbols(path, table):
    text = subprocess.check_output(['readelf', '--wide', '--symbols', path], text=True,
                                   env={**os.environ, 'LC_ALL': 'C'}, timeout=30)
    found = defaultdict(list)
    member, active = '', False
    for line in text.splitlines():
        if line.startswith('File: '):
            member, active = line[6:], False
        elif line.startswith('Symbol table'):
            active = line.startswith(f"Symbol table '{table}' ")
        elif active:
            s = line.split()
            if len(s) >= 8 and s[7] in NAMES and s[6].isdigit():
                found[s[7]].append(((member, s[6], int(s[1], 16), int(s[2])), tuple(s[3:6])))
    return found


def entry(symbols, name):
    hit, = symbols[name]
    location, (kind, binding, visible) = hit
    if location[-1] <= 0 or kind != 'FUNC' or visible != 'DEFAULT' or (name in PAIRS and binding != 'WEAK'):
        raise ValueError(f'unexpected symbol type or binding: {name}')
    return location


def check(path, dynamic):
    static = read_symbols(path, '.symtab')
    dyn = read_symbols(path, '.dynsym') if dynamic else None
    for alias, body in PAIRS.items():
        target = entry(static, body)
        if entry(static, alias) != target or dynamic and entry(dyn, alias) != target:
            raise ValueError(f'{alias} has a different ELF entry than {body}')
    if entry(static, 'wctype_l') == entry(static, '__wctrans_l'):
        raise ValueError('wrong alias target accepted')
    print(f'{path.name}: both wide locale aliases share their checked entries; wrong target refused')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('archive', type=Path)
    parser.add_argument('dsos', type=Path, nargs='+')
    args = parser.parse_args()
    start = time.monotonic()
    check(args.archive, False)
    for dso in args.dsos:
        check(dso, True)
    print(f'wide ELF identity checks took {time.monotonic()-start:.3f}s')


if __name__ == '__main__':
    main()
