#!/usr/bin/env python3
"""Check the initial and restarted SIGEV_THREAD stack handoffs to serve."""
import argparse
import hashlib
import struct
import subprocess
from pathlib import Path

from elf import HEADER, MACHINE, SECTION, function, members, relocation_overlaps, require_index
from archive_check import Elf, Wrong
from exec_variadic import flip, refuse, signed, transition
from strlen_x86 import bv

SUFFIXES = tuple(b'_13velc_postimer8callback'+name for name in (b'3own', b'5ended', b'5serve'))
# Tail size, call-field offset in tail, SHA-256 after binding the call.
SPANS = {
    'x86_64': ((20, 12, '3fd7c5ca10c000bab71f238677c79ee1b762c8bebfe9822194019865e3b222b9'),
               (19, 11, 'f1ba8a2506b1eacb3cb43420f8a53e90c96348a3a426f3f227aa7b2a0af10741')),
    'aarch64': ((28, 16, '8309dc0f188a25533d9bdb055a88de8059e47784877065463c6d48d0224276e5'),
                (28, 16, 'dd24559ffe222fb0d888e8144956e1c31aca8aa8a49f6bfaca7be4330e667269')),
}


def require(ok, why='unknown timer handoff instruction'):
    if not ok:
        raise ValueError(why)


def archive(arch, image, controls=False):
    files, index = members(image, with_offsets=True)
    objects = {Elf(blob, name): (blob, origin) for name, blob, origin in files
               if any(s+b'\0' in blob for s in SUFFIXES)}
    symbols = []
    for suffix in SUFFIXES:
        (obj, sym), = [(o, s) for o in objects for s in o.symbols
                       if s.shndx and s.type == 2 and s.name.encode().endswith(suffix)]
        sec = obj.sections[sym.shndx]
        require(obj.machine == MACHINE[arch] and sec.type == 1 and sec.flags & 6 == 6
                and 0 <= sym.value < sym.value+sym.size <= len(sec.data)
                and (arch == 'x86_64' or sec.align >= 4 and not (sym.value | sym.size) & 3),
                'bad executable timer symbol')
        symbols.append((obj, sym))

    dest, serve = symbols[2]
    codes = []
    for i, ((obj, sym), (size, off, _)) in enumerate(zip(symbols[:2], SPANS[arch], strict=True)):
        end = sym.value+sym.size
        start = end-size
        require(start >= sym.value, 'timer tail outside function')
        code = obj.sections[sym.shndx].data[start:end]
        relocs = [r for r in obj.relocations[sym.shndx] if relocation_overlaps(obj.machine, start, end, r[0], r[2])]
        require(len(relocs) == 1, 'expected only the call relocation overlapping the timer tail')
        (at, ndx, kind, addend), = relocs
        ref = obj.symbols[ndx]
        x86 = arch == 'x86_64'
        bias = 4 if x86 else 0
        require(at == start+off and kind in ((2, 4) if x86 else (283,)), 'wrong timer call relocation')
        if ref.shndx:
            # A section symbol or local/nonpreemptible definition binds within this object.
            require(ref.bind == 0 or ref.visibility != 0, 'preemptible same-member timer call')
            owner, target = obj, ref
        else:
            (owner, target), = [(o, t) for o in objects for t in o.symbols if t.shndx and t.name == ref.name]
            require(ref.bind == 1 and target.bind == 1 and ref.visibility == target.visibility == 2,
                    'wrong archive timer target binding')
            require(sum(label == owner.label for label, _, _ in files) == 1, 'duplicate timer defining member name')
            require_index(index, target.name, owner.label)
        require(owner is dest and target.shndx == serve.shndx and target.value+addend+bias == serve.value,
                'archive timer call does not reach serve')
        require(transition(arch, code, off, 0, call=True)[1] == code, 'noncanonical archive timer call')
        codes.append(code)
        if controls and i == 1:
            # Widen the immediately preceding relocation, preserving its offset
            # and all section bytes. Its last four bytes now cover the tail.
            blob, origin = objects[obj]
            header = struct.unpack_from(HEADER, blob)
            sections = struct.iter_unpack(SECTION, blob[header[6]:header[6]+header[11]*header[12]])
            field, = [origin+pos+8 for sec in sections if sec[1] == 4 and sec[7] == sym.shndx
                      for pos in range(sec[4], sec[4]+sec[5], 24)
                      if struct.unpack_from('<Q', blob, pos)[0] == start-4]
            overlap = 'expected only the call relocation overlapping the timer tail'
            kinds = ((1, overlap), (19, None)) if x86 else ((257, overlap), (307, overlap), (281, None))
            for kind, reason in kinds:
                wrong = image[:field]+struct.pack('<I', kind)+image[field+4:]
                refuse(lambda: archive(arch, wrong), reason or
                       f'unsupported relocation write range: machine {obj.machine}, type {kind}')
    return codes, [s.name.encode() for _, s in symbols]


def canonical(arch, code, off, va, dest):
    target, clean = transition(arch, code, off, va, call=True)
    require(target == dest, 'linked timer call does not reach serve')
    return clean


def linked(arch, image, names):
    (_, _, dest, _), = function(image, MACHINE[arch], names[2])
    codes = []
    for name, (size, off, _) in zip(names[:2], SPANS[arch], strict=True):
        (_, code, base, _), = function(image, MACHINE[arch], name)
        require(len(code) >= size, 'timer tail outside function')
        va, code = base+len(code)-size, code[-size:]
        codes.append(canonical(arch, code, off, va, dest))
        refuse(lambda: canonical(arch, flip(code, off), off, va, dest), 'linked timer call does not reach serve')
    return codes


def pin(arch, i, code):
    require(hashlib.sha256(code).hexdigest() == SPANS[arch][i][2], 'timer canonical byte hash changed')


def add(v, n):
    return f'(bvadd {v} {bv(n)})'


def decode(arch, first, again):
    # The two setup tails do not read or write any other data memory.
    if arch == 'x86_64':
        require(first[:4] == bytes.fromhex('488d4424') and first[5:9] == bytes.fromhex('4889e748')
                and first[9:11] == bytes.fromhex('8920') and first[11:] == bytes.fromhex('e8000000000f0b0f0b'))
        require(again[:3] == bytes.fromhex('488d43') and again[4:8] == bytes.fromhex('4889df48')
                and again[8] in (0x8b, 0x8d) and again[9:] == bytes.fromhex('20e8000000000f0b0f0b'))
        return 0, signed(first[4], 8), signed(again[3], 8), again[8] == 0x8b, 0
    f, a = struct.unpack('<7I', first), struct.unpack('<7I', again)
    require(f[0] & 0xffc003ff == 0x910003e0 and f[1] & 0xffc003ff == 0x91000161
            and f[2:4] == (0x910003e9, 0xf9000029))
    require(a[0] & 0xffc003ff == 0x91000261 and a[1:3] == (0xaa1303e0, 0xf9400029)
            and a[3] & 0xffc003ff == 0x9100013f)
    require(f[4:] == a[4:] == (0x94000000, 0xd4200020, 0xd4200020))
    return f[0] >> 10 & 4095, f[1] >> 10 & 4095, a[0] >> 10 & 4095, True, a[3] >> 10 & 4095


def query(arch, first, again):
    x = arch == 'x86_64'
    to_timer, put, get, loads, shift = decode(arch, first, again)
    timer = add('sp', 0 if x else 8)
    save = add('sp' if x else timer, put)
    reload = add('callback', get)
    saved_memory = f'(store memory {save} sp)'
    # `renew` and `serve` preserve the timer until the re-entry (a premise).
    rsp = add(f'(select {saved_memory} {reload})' if loads else reload, shift)
    bad = [f'(distinct {add("sp", to_timer)} {timer})', f'(distinct {save} {add(timer,16)})',
           f'(distinct {reload} {add("callback",16)})', f'(distinct {rsp} sp)']
    for new_sp in ('sp', rsp):
        entry = add(new_sp, -8 if x else 0)
        bad.append(f'(distinct ((_ extract 3 0) {entry}) {"#x8" if x else "#x0"})')
        if x:
            bad.append(f'(bvuge {entry} sp)')
    end = add('sp', 40 if x else 64)
    bad.extend((f'(bvult {save} sp)', f'(bvugt {add(save,8)} {end})', f'(bvuge {save} {add(save,8)})'))
    return f'''(set-logic QF_AUFBV)
(declare-const memory (Array (_ BitVec 64) (_ BitVec 64)))
(declare-const sp (_ BitVec 64))
(declare-const callback (_ BitVec 64))
(assert (= ((_ extract 3 0) sp) #x0))
(assert (bvuge sp (_ bv16 64)))
(assert (bvugt {end} sp))
(assert (= callback {timer}))
(assert (or {' '.join(bad)}))
(check-sat)'''


def prove(arch, codes, z3):
    first, again = codes
    if arch == 'x86_64':
        bad = ((flip(first, 4, 8), again), (first, flip(again, 3, 8)), (first, flip(again, 8, 6)))
    else:
        bad = ((flip(first, 5, 32), again), (first, flip(again, 1, 32)), (first, flip(again, 13, 32)))
    programs = [query(arch, *pair) for pair in (codes, *bad)]
    run = subprocess.run([z3, '-in', '-smt2'], input='\n(reset)\n'.join(programs),
                         capture_output=True, text=True, check=True, timeout=10)
    require(run.stdout.splitlines() == ['unsat', 'sat', 'sat', 'sat'] and not run.stderr,
            f'wrong timer context verdict: {run.stdout.strip()} {run.stderr.strip()}')
    for wrong in bad:
        for i, code in enumerate(wrong):
            if code != codes[i]:
                refuse(lambda: pin(arch, i, code), 'timer canonical byte hash changed')


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('arch', choices=MACHINE)
    p.add_argument('artifacts', type=Path, nargs='+')
    p.add_argument('--z3', required=True)
    a = p.parse_args()
    try:
        for i, (ar, so) in enumerate(zip(a.artifacts[::2], a.artifacts[1::2], strict=True)):
            image = so.read_bytes()
            codes, names = archive(a.arch, ar.read_bytes(), controls=(i == 0))
            if i == 0:
                wrong = image[:16]+struct.pack('<H', 1)+image[18:]
                refuse(lambda: linked(a.arch, wrong, names), 'expected ELF ET_DYN interpreter')
            for artifact in (codes, linked(a.arch, image, names)):
                for i, code in enumerate(artifact):
                    pin(a.arch, i, code)
        prove(a.arch, codes, a.z3)
    except (OSError, ValueError, Wrong, struct.error, subprocess.SubprocessError) as exc:
        p.exit(1, f'timer context: {exc}\n')
    print(f'{a.arch}: timer context stack and frame UNSAT; wrong slots and resume SAT; '
          'hash, linked call, wide/unsupported relocation and ET_REL controls refused')


if __name__ == '__main__':
    main()
