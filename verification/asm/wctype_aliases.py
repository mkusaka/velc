#!/usr/bin/env python3
"""Check wide locale or legacy alias entries against audited Rust bodies."""
import argparse
from collections import defaultdict
import os
from pathlib import Path
import subprocess
import time

WIDE = {'wctype_l': '__wctype_l', 'wctrans_l': '__wctrans_l'}
WIDE.update({f'isw{kind}_l': f'__isw{kind}_l' for kind in
             'alnum alpha blank cntrl ctype digit graph lower print punct space upper xdigit'.split()})
WIDE.update({f'{name}_l': f'__{name}_l' for name in ('towlower', 'towupper', 'towctrans')})
LEGACY = {
    'endutent': 'endutxent', 'setutent': 'setutxent', 'getutent': 'getutxent', 'getutid': 'getutxid',
    'getutline': 'getutxline', 'pututline': 'pututxline', 'updwtmp': 'updwtmpx',
    'endnetent': 'endhostent', 'setnetent': 'sethostent',
    'strcoll_l': '__strcoll_l', 'wcscoll_l': '__wcscoll_l', 'stpncpy': '__stpncpy',
    'pthread_equal': '__velc_equal', 'thrd_equal': '__velc_equal',
}
LEGACY.update({f'__{name}_internal': name for name in 'strtol strtoll strtoimax strtoul strtoull strtoumax'.split()})


def read_symbols(path, table, names):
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
            if len(s) >= 8 and s[7] in names and s[6].isdigit():
                found[s[7]].append(((member, s[6], int(s[1], 16), int(s[2])), tuple(s[3:6])))
    return found


def entry(symbols, name, pairs):
    if len(symbols[name]) != 1:
        raise ValueError(f'expected one definition of {name}, found {len(symbols[name])}')
    (location, (kind, binding, visible)), = symbols[name]
    if (location[-1] <= 0 or kind != 'FUNC' or (visible != 'DEFAULT' and name != '__velc_equal')
            or (name in pairs and binding != 'WEAK')):
        raise ValueError(f'unexpected symbol type or binding: {name}')
    return location


def check(path, dynamic, pairs):
    with path.open('rb') as f:
        head = f.read(18)
    if dynamic:
        if head[:7] != b'\x7fELF\x02\x01\x01' or head[16:18] != b'\x03\x00':
            raise ValueError(f'{path}: expected an ELF64 DSO')
    elif not head.startswith(b'!<arch>\n'):
        raise ValueError(f'{path}: expected an archive')
    names = set(pairs) | set(pairs.values())
    static = read_symbols(path, '.symtab', names)
    dyn = read_symbols(path, '.dynsym', names) if dynamic else None
    for alias, body in pairs.items():
        target = entry(static, body, pairs)
        if entry(static, alias, pairs) != target or dynamic and entry(dyn, alias, pairs) != target:
            raise ValueError(f'{alias} has a different ELF entry than {body}')
    wrong = (('wctype_l', '__wctrans_l'), ('iswalpha_l', '__iswdigit_l'), ('towlower_l', '__towupper_l'))
    for alias, body in wrong if pairs is WIDE else (('endutent', 'getutxent'),):
        if entry(static, alias, pairs) == entry(static, body, pairs):
            raise ValueError(f'wrong alias target accepted: {alias} to {body}')
    print(f'{path.name}: {len(pairs)} aliases share their checked entries; wrong target refused')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--legacy', action='store_true', help='check the legacy database and thread-equality aliases')
    parser.add_argument('archive', type=Path)
    parser.add_argument('dsos', type=Path, nargs='+')
    args = parser.parse_args()
    start = time.monotonic()
    pairs = LEGACY if args.legacy else WIDE
    check(args.archive, False, pairs)
    for dso in args.dsos:
        check(dso, True, pairs)
    print(f'ELF alias identity checks took {time.monotonic()-start:.3f}s')


if __name__ == '__main__':
    main()
