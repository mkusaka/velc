#!/usr/bin/env python3
"""Check wide locale or legacy alias entries against audited Rust bodies."""
import argparse
from collections import defaultdict
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time

from elf import defined_export, refuse

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / 'tools'))
from archive_check import EXEC, Elf  # noqa: E402

COLLATION = {'strcoll_l': '__strcoll_l', 'wcscoll_l': '__wcscoll_l'}
HOSTED_STRINGS = {'stpcpy': '__stpcpy', 'stpncpy': '__stpncpy', 'strchrnul': '__strchrnul', 'memrchr': '__memrchr'}
PRIVATE = {'__velc_equal', '__velc_self', '__qsort_r', '__gmtime_r', '__fstat', '__fstatat', '__ptsname_r',
           '__velc_reallocarray', *HOSTED_STRINGS.values()}
WIDE = {'wctype_l': '__wctype_l', 'wctrans_l': '__wctrans_l'}
WIDE.update({f'isw{kind}_l': f'__isw{kind}_l' for kind in
             'alnum alpha blank cntrl ctype digit graph lower print punct space upper xdigit'.split()})
WIDE.update({f'{name}_l': f'__{name}_l' for name in ('towlower', 'towupper', 'towctrans')})
STDIO_STATUS = {
    'clearerr_unlocked': 'clearerr', 'feof_unlocked': 'feof', 'ferror_unlocked': 'ferror',
    '_IO_feof_unlocked': 'feof', '_IO_ferror_unlocked': 'ferror', 'fileno_unlocked': 'fileno',
}
LEGACY = {
    'endutent': 'endutxent', 'setutent': 'setutxent', 'getutent': 'getutxent', 'getutid': 'getutxid',
    'getutline': 'getutxline', 'pututline': 'pututxline', 'updwtmp': 'updwtmpx',
    'endnetent': 'endhostent', 'setnetent': 'sethostent', 'qsort_r': '__qsort_r',
    'gmtime_r': '__gmtime_r', 'fpurge': '__fpurge', 'fstat': '__fstat', 'fstatat': '__fstatat',
    '__freelocale': 'freelocale', 'uselocale': '__uselocale', 'duplocale': '__duplocale', 'ptsname_r': '__ptsname_r',
    'reallocarray': '__velc_reallocarray',
    **COLLATION, **HOSTED_STRINGS, **STDIO_STATUS,
    'pthread_equal': '__velc_equal', 'thrd_equal': '__velc_equal',
    'pthread_self': '__velc_self', 'thrd_current': '__velc_self',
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
    if (location[-1] <= 0 or kind != 'FUNC' or (visible != 'DEFAULT' and name not in PRIVATE)
            or (name in pairs and binding != ('GLOBAL' if name == 'reallocarray' else 'WEAK'))):
        raise ValueError(f'unexpected symbol type or binding: {name}')
    return location


def archive_body(path, place):
    # The splitter deliberately puts strong public and private allocator names
    # in separate members. Use the independent archive reader to compare code.
    member, section, at, size = place
    _, sep, name = member.rpartition('(')
    if not sep or not name.endswith(')'):
        raise ValueError(f'invalid archive member location: {member}')
    name = name.removesuffix(')')
    obj = Elf(subprocess.check_output(['ar', 'p', path, name], timeout=30), name)
    text = obj.sections[int(section)]
    if not text.flags & EXEC or at + size > len(text.data):
        raise ValueError(f'{name} has no complete executable symbol span')
    relas = tuple((off - at, kind, obj.symbols[symbol], addend)
                  for off, symbol, kind, addend in sorted(obj.relocations[int(section)])
                  if at <= off < at + size)
    return obj.machine, text.data[at:at + size], relas


def same_allocator_copy(first, second):
    if first != second:
        raise ValueError('reallocarray archive copies differ in code or relocations')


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
        public = entry(static, alias, pairs)
        if alias == 'reallocarray' and not dynamic:
            code = archive_body(path, public)
            same_allocator_copy(code, archive_body(path, target))
            refuse(lambda: same_allocator_copy(code, archive_body(path, entry(static, '__fstat', pairs))),
                   'reallocarray archive copies differ in code or relocations')
            continue
        if public != target or dynamic and entry(dyn, alias, pairs) != target:
            raise ValueError(f'{alias} has a different ELF entry than {body}')
        if dynamic and body not in PRIVATE and entry(dyn, body, pairs) != target:
            raise ValueError(f'dynamic {body} has a different ELF entry than its checked body')
        if dynamic and body in PRIVATE and dyn[body]:
            raise ValueError(f'private owner {body} has a dynamic entry')
    wrong = (('wctype_l', '__wctrans_l'), ('iswalpha_l', '__iswdigit_l'), ('towlower_l', '__towupper_l'))
    if pairs is HOSTED_STRINGS:
        wrong = (('stpncpy', '__stpcpy'), ('strchrnul', '__stpcpy'))
    elif pairs is COLLATION:
        wrong = (('strcoll_l', '__wcscoll_l'),)
    elif pairs is LEGACY:
        wrong = (('endutent', 'getutxent'), ('fstat', '__fstatat'), ('uselocale', 'freelocale'))
    for alias, body in wrong:
        if entry(static, alias, pairs) == entry(static, body, pairs):
            raise ValueError(f'wrong alias target accepted: {alias} to {body}')
    print(f'{path.name}: {len(pairs)} aliases share their checked entries; wrong target refused')


def refuse_retargeted(path, pairs, symbol, replacement, message):
    image = path.read_bytes()
    _, _, original = defined_export(image, symbol)
    _, _, other = defined_export(image, replacement)
    # Preserve st_name, type, binding and visibility; retarget only the dynamic row.
    wrong = image[:original+6] + image[other+6:other+24] + image[original+24:]
    with tempfile.TemporaryDirectory() as tmp:
        dso = Path(tmp) / path.name
        dso.write_bytes(wrong)
        refuse(lambda: check(dso, True, pairs), message)
    print(f'{path.name}: retargeted {symbol.decode()} dynamic entry refused')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    group = parser.add_mutually_exclusive_group()
    group.add_argument('--legacy', action='store_true', help='check the legacy database, collation, string, integer and thread aliases')
    group.add_argument('--collation', action='store_true', help='check just the two collation pairs')
    group.add_argument('--hosted-strings', action='store_true', help='check the other hosted string aliases')
    parser.add_argument('archive', type=Path)
    parser.add_argument('dsos', type=Path, nargs='+')
    args = parser.parse_args()
    start = time.monotonic()
    pairs = LEGACY if args.legacy else COLLATION if args.collation else HOSTED_STRINGS if args.hosted_strings else WIDE
    check(args.archive, False, pairs)
    for dso in args.dsos:
        check(dso, True, pairs)
        if args.collation:
            refuse_retargeted(dso, COLLATION, b'__strcoll_l', b'__wcscoll_l',
                              'dynamic __strcoll_l has a different ELF entry than its checked body')
        if args.legacy:
            refuse_retargeted(dso, LEGACY, b'feof_unlocked', b'ferror',
                              'feof_unlocked has a different ELF entry than feof')
    print(f'ELF alias identity checks took {time.monotonic()-start:.3f}s')


if __name__ == '__main__':
    main()
