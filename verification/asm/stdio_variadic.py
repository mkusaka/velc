#!/usr/bin/env python3
"""Check the shipped format, scan, diagnostic and monetary variadic frames."""
import argparse
import hashlib
import struct
import subprocess
from pathlib import Path

from elf import MACHINE, defined_export, extra_index_entry, function, members, relocation_overlaps, require_index
from archive_check import Elf, Wrong
from exec_variadic import flip, refuse, transition
from stdio_variadic_model import query
from thread_launch import symbol_record

# The C prototypes, independent of the entry macro invocations.
ENTRIES = {
    'printf': ('vprintf', 1), 'fprintf': ('vfprintf', 2), 'snprintf': ('vsnprintf', 3),
    'sprintf': ('vsprintf', 2), 'asprintf': ('vasprintf', 2), 'dprintf': ('vdprintf', 2),
    'wprintf': ('vwprintf', 1), 'fwprintf': ('vfwprintf', 2), 'swprintf': ('vswprintf', 3),
    'scanf': ('vscanf', 1), 'fscanf': ('vfscanf', 2), 'sscanf': ('vsscanf', 2),
    'wscanf': ('vwscanf', 1), 'fwscanf': ('vfwscanf', 2), 'swscanf': ('vswscanf', 2),
    'warn': ('vwarn', 1), 'warnx': ('vwarnx', 1), 'err': ('verr', 2), 'errx': ('verrx', 2),
    'syslog': ('__velc_vsyslog', 2), 'strfmon': ('__velc_vmon', 3), 'strfmon_l': ('__velc_vmon_l', 4),
}
NARROW = ('scanf', 'fscanf', 'sscanf')
ALIASES = {name: '__isoc99_'+name for name in (*NARROW, 'wscanf', 'fwscanf', 'swscanf')}
PINS = {
    'x86_64': (
        'cc886dc160f2daba482c5fa0fc46cb91cf4676d5a1f2426c85bf994ca9e8315a',
        '12446bf82f17be89b73ad5dde9dc8ea088e2181ca743ba820256acc5de8f8aa1',
        '7f877629c388cca9c60dd9ae504b2bdd33f2b6d2cf945251ca07146c1b540d05',
        'e6f6c64798a6c3bef9eab3b438a06b859f06818c66cf8219646ec3da0c57c9a5',
    ),
    'aarch64': (
        '41be42238bc30860470f8d1608195396176df314ba9a457ccf31d76dbf80b257',
        '1fe8af76101287b180e4cb4bdb96d6be60e997e4797eba6dc6ffbc27574dab9c',
        'f0db9705a92a10bcfea3f9dadcc791a732359ac8a7e12f4cadfc92de88eeeaf0',
        'dd715824d1389f61ea54cc3436688b5fc2f1c772fcecb172025eef4e9a73a198',
    ),
    'narrow': (
        'f72b5f34155dc39176f095bfd6c91d3702842f32cd64038d133085fe255f42fb',
        '3c35e5a1ebf67aaf7e300048a0b78caba60e284e3d0fccce85c60b23ca73f11c',
    ),
}


def body_kind(arch, name):
    return 'narrow' if arch == 'x86_64' and name in NARROW else arch


def call_offset(arch, name):
    return {'narrow': 66 if name == 'scanf' else 61, 'x86_64': 140, 'aarch64': 72}[body_kind(arch, name)]


def pin(arch, name, code):
    if hashlib.sha256(code).hexdigest() != PINS[body_kind(arch, name)][ENTRIES[name][1]-1]:
        raise ValueError(f'{name} variadic canonical byte hash changed')


def archive(arch, image):
    files, index = members(image, with_offsets=True)
    locations = {}
    names = {*ENTRIES, *ALIASES.values(), *(helper for helper, _ in ENTRIES.values())}
    tokens = tuple(name.encode()+b'\0' for name in names)
    defs = {}
    for label, blob, origin in files:
        if any(token in blob for token in tokens):
            obj = Elf(blob, label)
            locations[obj] = blob, origin
            for sym in obj.symbols:
                if sym.name in names and sym.shndx and sym.bind:
                    if sym.name in defs:
                        raise ValueError(f'duplicate variadic archive definition of {sym.name}')
                    defs[sym.name] = obj, sym

    def definition(name, bind=1):
        obj, sym = defs[name]
        require_index(index, name, obj.label)
        sec = obj.sections[sym.shndx]
        end = sym.value+sym.size
        if (obj.machine != MACHINE[arch] or sym.type != 2 or sym.bind != bind
                or sym.visibility != (2 if name.startswith('__velc_') else 0)
                or sum(label == obj.label for label, _, _ in files) != 1
                or sec.type != 1 or sec.flags & 6 != 6 or not 0 <= sym.value < end <= len(sec.data)
                or arch == 'aarch64' and (sec.align < 4 or (sym.value | sym.size) & 3)):
            raise ValueError(f'not a valid variadic definition of {name}')
        return obj, sym, sec.data[sym.value:end]

    out = {}
    for name, (helper, _) in ENTRIES.items():
        obj, sym, code = definition(name)
        definition(helper)
        if name in ALIASES:
            owner, alias, _ = definition(ALIASES[name], 2)
            if owner is not obj or (alias.shndx, alias.value, alias.size) != (sym.shndx, sym.value, sym.size):
                raise ValueError(f'wrong variadic archive alias of {name}')
        rows = [r for r in obj.relocations[sym.shndx]
                if relocation_overlaps(obj.machine, sym.value, sym.value+len(code), r[0], r[2])]
        if len(rows) != 1:
            raise ValueError(f'wrong {name} archive call relocation count')
        at, ndx, kind, addend = rows[0]
        ref = obj.symbols[ndx]
        x = arch == 'x86_64'
        if (at-sym.value, kind, addend, ref.name, ref.bind, ref.shndx, ref.visibility) != (
                call_offset(arch, name), 4 if x else 283, -4 if x else 0,
                helper, 1, 0, 2 if helper.startswith('__velc_') else 0):
            raise ValueError(f'wrong {name} archive call relocation')
        if name == 'fprintf':
            blob, origin = locations[obj]
            reference = symbol_record(blob, origin, ndx) + 4
        out[name] = code
    return out, reference


def canonical(arch, name, code, va, helper_va):
    target, clean = transition(arch, code, call_offset(arch, name), va, call=True)
    if target != helper_va:
        raise ValueError(f'linked {name} call does not reach its v-entry')
    return clean


def linked(arch, image):
    def target(name, public):
        (_, code, va, _), = function(image, MACHINE[arch], name.encode(), public=public)
        if public and defined_export(image, name.encode())[:2] != (va, len(code)):
            raise ValueError(f'wrong dynamic variadic export of {name}')
        return va, code

    out = {}
    for name, (helper, _) in ENTRIES.items():
        va, code = target(name, True)
        if name in ALIASES and target(ALIASES[name], True) != (va, code):
            raise ValueError(f'wrong dynamic variadic alias of {name}')
        dest, _ = target(helper, not helper.startswith('__velc_'))
        out[name] = canonical(arch, name, code, va, dest)
        refuse(lambda: canonical(arch, name, flip(code, call_offset(arch, name)), va, dest),
               f'linked {name} call does not reach its v-entry')
    return out


def control_bindings(arch, ar, so, reference):
    refuse(lambda: archive(arch, extra_index_entry(ar, 'fprintf')),
           'archive index does not name only fprintf in its defining member')
    refuse(lambda: archive(arch, flip(ar, reference, 0x30)), 'wrong fprintf archive call relocation')

    def relocate(image, row, address):
        return image[:row+8]+struct.pack('<Q', address)+image[row+16:]

    addr, _, at = defined_export(so, b'fprintf')
    refuse(lambda: linked(arch, relocate(so, at, addr+4)), 'wrong dynamic variadic export of fprintf')
    alias = b'__isoc99_fscanf'
    _, _, dynamic = defined_export(so, alias)
    (_, _, _, [(_, static)]), = function(so, MACHINE[arch], alias, labels=(alias,), public=True)
    sscanf, _, _ = defined_export(so, b'sscanf')
    wrong = relocate(relocate(so, dynamic, sscanf), static, sscanf)
    refuse(lambda: linked(arch, wrong), 'wrong dynamic variadic alias of fscanf')


def prove(arch, codes, z3):
    cases = {(body_kind(arch, name), ENTRIES[name][1]): (name, code) for name, code in codes.items()}
    def model(name, code, clause=None):
        return query(arch, code, ENTRIES[name][1], body_kind(arch, name) == 'narrow', clause)

    positives = [model(name, code) for name, code in cases.values()]
    witnesses = [model(name, code, 'entry') for name, code in cases.values()]
    # Cursor offset, save register, overflow address, argument register, frame alignment.
    edits = {'x86_64': ((0x5c, 8), (0x26, 8), (0x6f, 8), (0x85, 8), (0x03, 8)),
             'narrow': ((0x1c, 8), (0x06, 8), (0x2c, 8), (0x39, 8), (0x03, 8), (0x24, 8)),
             'aarch64': ((0x34, 32), (0x18, 1), (0x29, 32), (0x44, 1), (0x01, 128))}
    controls = ('fprintf', 'fscanf') if arch == 'x86_64' else ('fprintf',)
    negatives, labels = [], []
    for name in controls:
        spill = 'GP spill' if name == 'fscanf' else 'vector spill'
        clauses = ('GP offset', spill, 'overflow pointer', 'cursor argument', 'call alignment')
        if name == 'fscanf':
            clauses += ('implementation FP literal',)
        for (at, mask), clause in zip(edits[body_kind(arch, name)], clauses, strict=True):
            wrong = flip(codes[name], at, mask)
            negatives.append(model(name, wrong, clause))
            labels.append(f'{name}: {clause}')
            refuse(lambda: pin(arch, name, wrong), f'{name} variadic canonical byte hash changed')
    run = subprocess.run([z3, '-in', '-smt2'], input='\n(reset)\n'.join(positives+witnesses+negatives),
                         capture_output=True, text=True, check=True, timeout=10)
    answers = run.stdout.splitlines()
    fixed = len(positives)+len(witnesses)
    if answers[:fixed] != ['unsat']*len(positives)+['sat']*len(witnesses) or run.stderr:
        raise ValueError(f'wrong stdio variadic frame or entry witness: {run.stdout.strip()} {run.stderr.strip()}')
    for label, verdict in zip(labels, answers[fixed:], strict=True):
        if verdict != 'sat':
            raise ValueError(f'wrong stdio variadic control verdict for {label}: {verdict}')
    print(f'{arch}: {len(positives)} va_list frames UNSAT and {len(witnesses)} entry premises SAT; SAT controls: '
          + '; '.join(labels))


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('arch', choices=MACHINE)
    p.add_argument('artifacts', type=Path, nargs='+')
    p.add_argument('--z3', required=True)
    args = p.parse_args()
    try:
        for i, (ar, so) in enumerate(zip(args.artifacts[::2], args.artifacts[1::2], strict=True)):
            a, s = ar.read_bytes(), so.read_bytes()
            codes, ref = archive(args.arch, a)
            for path, rows in ((ar, codes), (so, linked(args.arch, s))):
                for name, code in rows.items():
                    pin(args.arch, name, code)
                print(f'{path.name}: {len(rows)} variadic entries, six aliases and all v-entry calls checked')
            if i == 0:
                control_bindings(args.arch, a, s, ref)
        prove(args.arch, codes, args.z3)
    except (OSError, ValueError, KeyError, Wrong, struct.error, subprocess.SubprocessError) as exc:
        p.exit(1, f'stdio variadic: {exc}\n')


if __name__ == '__main__':
    main()
