#!/usr/bin/env python3
"""Bind the 14 checked locale-ctype bodies to their ELF alias entry points."""
import argparse
from pathlib import Path
import subprocess
import time

from elf import MACHINE, function, members

NAMES = tuple(name + '_l' for name in (
    'isalnum', 'isalpha', 'isblank', 'iscntrl', 'isdigit', 'isgraph', 'islower',
    'isprint', 'ispunct', 'isspace', 'isupper', 'isxdigit', 'tolower', 'toupper',
))


def identity(files, machine, alias, body, archive):
    label, target = alias.encode(), body.encode()
    hits = [row for _, image, _ in files if target + b'\0' in image
            for row in function(image, machine, target, labels=(label,), relocatable=archive)]
    if len(hits) != 1 or hits[0][3][0][0] != 0:
        raise ValueError(f'{alias} does not name the entry of {body}')
    return hits[0][2]


def check(arch, path, archive):
    data = path.read_bytes()
    if archive != data.startswith(b'!<arch>\n'):
        raise ValueError(f'{path}: wrong artifact type')
    files = members(data, with_offsets=True)[0] if archive else [('ELF', data, 0)]
    machine = MACHINE[arch]
    locations = {name: identity(files, machine, name, '__' + name, archive) for name in NAMES}
    if not archive:
        symbols = subprocess.check_output(['readelf', '-W', '--dyn-syms', path], text=True)
        for name, address in locations.items():
            for entry, binding in ((name, 'WEAK'), ('__' + name, 'GLOBAL')):
                rows = [s for line in symbols.splitlines() if len(s := line.split()) >= 8 and s[7] == entry]
                if (len(rows) != 1 or tuple(rows[0][3:6]) != ('FUNC', binding, 'DEFAULT')
                        or not rows[0][6].isdigit() or int(rows[0][1], 16) != address):
                    raise ValueError(f'{path}: incorrect dynamic binding of {entry}')
    try:
        identity(files, machine, 'isalpha_l', '__isdigit_l', archive)
    except ValueError as error:
        if not str(error).startswith(('expected one label in the executable span:', 'isalpha_l does not name')):
            raise
    else:
        raise ValueError(f'{path}: wrong alias target was accepted')
    print(f'{path.name}: {len(locations)} locale aliases share their checked body entries; wrong target refused')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('arch', choices=MACHINE)
    parser.add_argument('archive', type=Path)
    parser.add_argument('dso', type=Path, nargs='+')
    args = parser.parse_args()
    start = time.monotonic()
    check(args.arch, args.archive, True)
    for path in args.dso:
        check(args.arch, path, False)
    print(f'ELF identity checks took {time.monotonic()-start:.3f}s')


if __name__ == '__main__':
    main()
