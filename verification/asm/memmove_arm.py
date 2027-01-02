#!/usr/bin/env python3
"""Check the emitted AArch64 memmove against a single pre-copy snapshot."""
import argparse
from dataclasses import dataclass, replace
import hashlib
import struct
import subprocess
from pathlib import Path

from elf import locate, public_control
from archive_check import Wrong
from exec_variadic import flip, refuse
from memcpy_arm import (ALIGNED, BACK, FORWARD, M, PIN, Machine, State,
                        all_of, any_of, bv, diff, eq, le, lt, minus, norm, plus)

CHECKS = {0: 'entry', ALIGNED: 'aligned', BACK: 'backward', FORWARD: 'forward'}
DISJOINT = '(or (<= (+ p n) q) (<= (+ q n) p))'


@dataclass(frozen=True)
class MoveState(State):
    # Each load remembers exactly the stores which preceded it in this fragment.
    history: tuple = ()


class Move(Machine):
    def entry(self, start):
        s = super().entry(start)
        return MoveState(s.pc, s.reg)

    def loadstore(self, s, addr, size, reg, vector, load):
        out = super().loadstore(s, addr, size, reg, vector, load)
        if load:
            out = replace(out, history=out.history+((out.loads[-1], s.stores),))
        return out

    def cursor_at(self, cut, s):
        if cut == BACK:
            return s.reg[2].raw()
        if cut == FORWARD:
            return s.reg[9].raw()
        return s.reg[10].term if s.reg[10].base == 'p' else minus(s.reg[10].raw(), 'p')

    def pre(self, cut, s, cursor):
        if cut == ALIGNED:
            return all_of([DISJOINT, self.invariant(s, cursor)])
        keep = [eq(s.reg[0].raw(), 'p'), eq(s.reg[1].raw(), 'q')]
        if cut == BACK:
            return all_of([*keep, '(> p q)', '(< (- p q) n)',
                           lt(bv(128), cursor), le(cursor, 'n'), eq(s.reg[2].raw(), cursor)])
        return all_of([*keep, '(< p q)', '(< (- q p) n)',
                       le(cursor, 'n'), lt(bv(128), minus('n', cursor)),
                       eq(s.reg[2].raw(), 'n'), eq(s.reg[9].raw(), cursor),
                       eq(s.reg[8].raw(), minus(bv(0), cursor))])

    @staticmethod
    def clobbered(cut, load, stores):
        if cut == ALIGNED:
            return 'false'  # The separate bounds and disjoint allocations suffice.
        src = norm(load.offset)
        checks = []
        for off, size, _ in stores:
            dst = norm(off)
            if cut == BACK:
                checks.append(f'(< {dst} (+ {src} {load.size}))')
            elif cut == FORWARD:
                checks.append(f'(< {src} (+ {dst} {size}))')
            else:
                # No direction premise at entry: compare the physical spans.
                checks.append(all_of([f'(< (+ q {src}) (+ p {dst} {size}))',
                                      f'(< (+ p {dst}) (+ q {src} {load.size}))']))
        return any_of(checks) if checks else 'false'

    def bad(self, start, end, s):
        # The prefix or suffix copied before this fragment still has its
        # snapshot value. At p=q even the untouched bytes already match.
        known = ['(= p q)']
        faults = []
        if start == BACK:
            known.append(le('cursor', 'probe'))
        elif start:
            known.append(lt('probe', 'cursor'))
        for item, stores in s.history:
            faults.append(f'(not {self.within(item.offset, item.size)})')
            faults.append(self.clobbered(start, item, stores))
            # The directional address ordering puts every old write outside
            # this load if the whole load is still in the unprocessed band.
            if start == BACK:
                faults.append(f'(> (+ {norm(item.offset)} {item.size}) cursor)')
            elif start == FORWARD:
                faults.append(lt(item.offset, 'cursor'))
        for at, size, item in s.stores:
            known.append(lt(minus('probe', at), bv(size)))
            faults += [f'(not {self.within(at, size)})', diff(at, item.offset)]
            if size != item.size:
                faults.append('true')
        needs = [lt('probe', 'n')]
        if end is None:
            faults.append(diff(s.reg[0].raw(), 'p'))
        else:
            cursor = self.cursor_at(end, s)
            faults.append(f'(not {self.pre(end, s, cursor)})')
            needs.append(le(cursor, 'probe') if end == BACK else lt('probe', cursor))
            # Keep the still-unprocessed destination subrange unwritten on
            # a directional back edge, so it cannot alias its own future reads.
            if end == BACK:
                faults.extend(lt(at, cursor) for at, _, _ in s.stores)
            elif end == FORWARD:
                faults.extend(f'(> (+ {norm(at)} {size}) {norm(cursor)})' for at, size, _ in s.stores)
            if start:
                if end != start:
                    faults.append('true')
                else:
                    delta = {BACK: -128, FORWARD: 128, ALIGNED: 64}[start]
                    faults.append(diff(cursor, plus('cursor', bv(delta))))
        faults.append(all_of([*needs, f'(not {any_of(known)})']))
        return all_of([*s.path, any_of(faults)])

    def script(self, only=None, witness=None):
        queries = []
        for start, label in CHECKS.items():
            paths = list(self.fragment(start))
            if only and label != only:
                continue
            if witness:
                # Use a concrete length, cursor and gap, but check actual
                # physical overlap rather than just the sufficient ordering.
                faults = any_of([all_of([*s.path, any_of([self.clobbered(0, item, stores)
                                                         for item, stores in s.history])])
                                 for s, _ in paths])
            else:
                faults = any_of([self.bad(start, end, s) for s, end in paths])
            queries += [f'(echo "{label}")', '(push 1)']
            if witness:
                queries.append(f'(assert {witness})')
            if start:
                queries.append(f'(assert {self.pre(start, self.entry(start), "cursor")})')
            queries.extend([f'(assert {faults})', '(check-sat)', '(pop 1)'])
        if self.decoded != set(range(len(self.code))):
            raise ValueError('memmove bytes outside decoded fragments')
        return '\n'.join(['(set-logic QF_LIA)',
            *(f'(declare-const {var} Int)' for var in ('p', 'q', 'n', 'probe', 'cursor', *(f'x{i}' for i in range(31)))),
            *(f'(assert (<= 0 {v} {M-1}))' for v in ('p', 'q', 'n', 'probe', 'cursor')),
            f'(assert (<= (+ p n) {M-1}))', f'(assert (<= (+ q n) {M-1}))', *self.defs, *queries])


def solve(code, z3, only=None, witness=None):
    run = subprocess.run([z3, '-in', '-smt2'], input=Move(code).script(only, witness), text=True,
                         capture_output=True, check=True, timeout=20)
    answers = run.stdout.splitlines()
    labels = [only] if only else list(CHECKS.values())
    if answers[::2] != labels or len(answers) != 2*len(labels) or run.stderr:
        raise ValueError(f'wrong AArch64 memmove verdict: {answers} {run.stderr.strip()}')
    return answers[1::2]


def pinned(image):
    member, offset, code = locate(image, 'aarch64', 'memmove', public=True)
    if hashlib.sha256(code).hexdigest() != PIN:
        raise ValueError('AArch64 memmove byte hash changed')
    return member, offset, code


def check(paths, z3):
    checked = None
    for archive, path in zip((True, False), paths, strict=True):
        image = path.read_bytes()
        if image.startswith(b'!<arch>\n') != archive:
            raise ValueError('expected an archive followed by an ELF interpreter')
        member, at, code = pinned(image)
        public_control(image, 'aarch64', 'memmove')
        bad_branch = flip(code, 0x3c)
        aligned_stride = flip(code, 0x145, 4)
        # In each direction, store the pair that can overwrite later reads.
        early_back = code[:0x64]+code[0x7c:0x80]+code[0x64:0x7c]+code[0x80:]
        early_forward = (code[:0x1a8]+code[0x1c0:0x1c8]+code[0x1d4:0x1d8]
                         +code[0x1a8:0x1c0]+code[0x1c8:0x1d4]+code[0x1d8:])
        controls = (('entry', bad_branch), ('aligned', aligned_stride),
                    ('backward', early_back), ('forward', early_forward))
        if checked is None:
            if solve(code, z3) != ['unsat']*len(CHECKS):
                raise ValueError('AArch64 memmove violates its contract')
            wrong = Move(bytes.fromhex('f30300aa') + code[4:])  # MOV X19,X0
            refuse(lambda: wrong.step(wrong.entry(0)), 'copy writes a non-scratch register or SP')
            witnesses = {'backward': '(and (= n 129) (= cursor 129) (= (- p q) 1))',
                         'forward': '(and (= n 129) (= cursor 0) (= (- q p) 96))'}
            for label, wrong in controls:
                if solve(wrong, z3, label, witnesses.get(label)) != ['sat']:
                    raise ValueError(f'wrong memmove {label} did not give SAT')
        for _, wrong in controls:
            refuse(lambda: pinned(image[:at]+wrong+image[at+len(code):]), 'AArch64 memmove byte hash changed')
        checked = code
        print(f'{path.name}({member}): memmove frame and snapshot UNSAT; '
              'wrong direction, stride and early stores SAT; public entry and hashes checked')


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('archive', type=Path)
    p.add_argument('dso', type=Path)
    p.add_argument('--z3', required=True)
    a = p.parse_args()
    try:
        check((a.archive, a.dso), a.z3)
    except (OSError, ValueError, struct.error, Wrong, subprocess.SubprocessError) as err:
        p.exit(1, f'AArch64 memmove: {err}\n')


if __name__ == '__main__':
    main()
