#!/usr/bin/env python3
"""Check the shipped no-op __cxa_finalize on both native C ABIs."""
import argparse
import os
from pathlib import Path
import subprocess

from elf import locate, public_control, refuse

NAME = '__cxa_finalize'
# x86-64 returns through the caller's stack address; AArch64 through X30.
RET = {'x86_64': b'\xc3', 'aarch64': bytes.fromhex('c0 03 5f d6')}
STORE = {'x86_64': b'\xaa', 'aarch64': bytes.fromhex('00 00 00 b9')}
OBLIGATION = 'finalize must do nothing except return to the C caller'


def check(image, arch):
    _, at, code = locate(image, arch, NAME, public=True)
    if code != RET[arch]:
        raise ValueError(OBLIGATION)
    return at


def check_hosted(path):
    # The hosted DSO need not carry both kinds of dynamic hash table.
    rows = subprocess.check_output(['readelf', '--dyn-syms', '--wide', path], text=True,
                                   env={**os.environ, 'LC_ALL': 'C'}, timeout=30)
    if "Symbol table '.dynsym'" not in rows:
        raise ValueError('missing hosted dynamic symbol table')
    if any(len(s) >= 8 and s[6] != 'UND' and s[7].split('@', 1)[0] == NAME
           for s in map(str.split, rows.splitlines())):
        raise ValueError('hosted DSO defines the runtime finalizer')


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('arch', choices=RET)
    cli.add_argument('archive', type=Path)
    cli.add_argument('owned', type=Path)
    cli.add_argument('--hosted', type=Path)
    args = cli.parse_args()
    for path in (args.archive, args.owned):
        image = path.read_bytes()
        at = check(image, args.arch)
        wrong = image[:at] + STORE[args.arch] + image[at + len(RET[args.arch]):]
        refuse(lambda: check(wrong, args.arch), OBLIGATION)
        public_control(image, args.arch, NAME)
        print(f'{path.name}: {NAME} returns without effects; planted store and wrong owner refused')
    if args.hosted:
        refuse(lambda: check_hosted(args.owned), 'hosted DSO defines the runtime finalizer')
        check_hosted(args.hosted)
        print(f'{args.hosted.name}: no {NAME} definition; owned DSO refused as hosted')


if __name__ == '__main__':
    main()
