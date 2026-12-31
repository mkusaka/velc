"""Check the overlap paths of the x86-64 copy bodies against their initial image."""
from dataclasses import replace
import subprocess

from memory_x86_elf import pin, refuse, xor_byte
from memcpy_x86_model import Copy, SAVED
from memcpy_arm import Value, M, all_of, any_of, bv, diff, eq, le, lt, minus, norm, plus

BACK = {2041: (0x250, 0x380, 0x4c0), 2057: (0x400, 0x460, 0x4b0), 1320: (0xb0,)}
RIGHT = '(and (> p q) (< (- p q) n))'
LEFT = '(and (< p q) (< (- q p) n))'


class Move(Copy):
    def __init__(self, code):
        super().__init__(code)
        self.track_order = True
        self.back = BACK[len(code)]

    def entry(self, start):
        s = super().entry(start)
        if start not in self.back:
            return s
        r = list(s.regs)
        if self.sse2:
            r[2],r[0] = Value(minus('cur','64')),Value('64')
        else:
            r[2] = Value('cur')
            r[0],r[1] = Value(bv(-128),'q'),Value(bv(-128),'p')
            if start == self.back[1 if len(self.code) == 2041 else 2]:
                r[9] = Value('64')
        return replace(s,regs=tuple(r))

    def paths(self, start):
        todo = [self.entry(start)]
        while todo:
            s = todo.pop()
            if s.trace and (s.pc in self.loops or s.pc in self.back):
                yield s,s.pc
                continue
            edges,end = self.step(s)
            todo.extend(edges)
            if end:
                yield end,None

    def cursor_at(self, cut, s):
        if cut not in self.back:
            return s.regs[8].raw()
        return plus(s.regs[2].raw(),'64') if self.sse2 else s.regs[2].raw()

    def invariant(self, at, s, cursor):
        if at not in self.back:
            return all_of([LEFT, super().invariant(at,s,cursor)])
        r = s.regs
        want = [RIGHT, eq(r[7].raw(),'p'), eq(r[6].raw(),'q'), lt('128',cursor), le(cursor,'n')]
        if self.sse2:
            want.extend([eq(r[0].raw(),'64'),eq(r[2].raw(),minus(cursor,'64'))])
        else:
            want.extend([eq(r[2].raw(),cursor),eq(r[0].raw(),minus('q','128')),eq(r[1].raw(),minus('p','128'))])
            if at == self.back[1 if len(self.code) == 2041 else 2]:
                want.append(eq(r[9].raw(),'64'))
        if s.stack != self.saved:
            want.append('false')
        return all_of(want)

    @staticmethod
    def clobbered(load, stores):
        src = norm(load.at)
        checks = []
        for off, width, _ in stores:
            dst = norm(off)
            checks.append(all_of([f'(< (+ q {src}) (+ p {dst} {norm(width)}))',
                                  f'(< (+ p {dst}) (+ q {src} {norm(load.size)}))']))
        return any_of(checks) if checks else 'false'

    def stale(self, cut, load, stores):
        if not stores:
            return 'false'
        # Within a directional loop, the 128-byte band's edge separates
        # the stores of this iteration from the terminal tail's reads.
        if cut in self.back:
            edge = '(- cur 128)'
            return any_of([f'(> (+ {norm(load.at)} {norm(load.size)}) {edge})',
                           *(f'(< {norm(off)} {edge})' for off,_,_ in stores)])
        if cut in self.loops:
            edge = '(+ cur 128)'
            return any_of([f'(< {norm(load.at)} {edge})',
                           *(f'(> (+ {norm(off)} {norm(size)}) {edge})' for off,size,_ in stores)])
        return self.clobbered(load,stores)

    def fault(self, start, s, dest):
        known = ['(= p q)']
        bad = ['true'] if s.used_rep else []
        if start in self.back:
            known.append(le('cur','probe'))
        elif start:
            known.append(lt('probe','cur'))
        for item, stores in s.history:
            bad.extend([f'(not {self.within(item.at,item.size)})', self.stale(start,item,stores)])
            if start in self.back:
                bad.append(f'(> (+ {norm(item.at)} {norm(item.size)}) cur)')
            elif start:
                bad.append(lt(item.at,'cur'))
        for at,size,item in s.stores:
            bad.extend([f'(not {self.within(at,size)})',diff(at,item.at),diff(size,item.size)])
            known.append(lt(minus('probe',at),size))
        needs = [lt('probe','n')]
        if dest is None:
            bad.extend([diff(s.regs[0].raw(),'p'), 'true' if s.stack or any(s.regs[i]!=v for i,v in SAVED) else 'false'])
        else:
            cur = self.cursor_at(dest,s)
            bad.append(f'(not {self.invariant(dest,s,cur)})')
            if dest in self.back:
                needs.append(le(cur,'probe'))
                bad.extend(lt(at,cur) for at,_,_ in s.stores)
            else:
                needs.append(lt('probe',cur))
                bad.extend(f'(> (+ {norm(at)} {norm(size)}) {norm(cur)})' for at,size,_ in s.stores)
            if start:
                delta = -128 if start in self.back else 128
                bad.append('true' if dest != start else diff(cur,plus('cur',bv(delta))))
        bad.append(all_of([*needs,f'(not {any_of(known)})']))
        return all_of([*s.path,any_of(bad)])

    def query(self, only=None, witness=None):
        queries=[]
        for start in (0,*self.loops,*self.back):
            if only is not None and start != only:
                continue
            if witness:
                fault = any_of([all_of([*s.path,any_of([self.clobbered(item,stores) for item,stores in s.history])])
                                for s,_ in self.paths(start)])
            else:
                fault = any_of([self.fault(start,s,end) for s,end in self.paths(start)])
            queries.extend([f'(echo "{start:x}")','(push 1)'])
            if start:
                queries.append(f'(assert {self.invariant(start,self.entry(start),"cur")})')
            if witness:
                queries.append(f'(assert {witness})')
            queries.extend([f'(assert {fault})','(check-sat)','(pop 1)'])
        return '\n'.join(['(set-logic QF_LIA)',*(f'(declare-const {v} Int)' for v in ('p','q','n','probe','cur','save15','save14','save3','level','detected')),
                          *(f'(assert (<= 0 {v} {M-1}))' for v in ('p','q','n','probe','cur')),
                          f'(assert (<= (+ p n) {M-1}))',f'(assert (<= (+ q n) {M-1}))',
                          f'(assert (or {LEFT} {RIGHT} (= p q)))','(assert (or (<= 0 level 2) (= level 255)))',
                          '(assert (<= 0 detected 2))',*self.defs,*queries])


def check_overlap(code, flavor, expected_pin, z3):
    def check(body, expected, only=None, witness=None):
        m = Move(body)
        run = subprocess.run([z3, '-in', '-smt2'], input=m.query(only,witness), text=True,
                             capture_output=True, check=True, timeout=18)
        if run.stdout.splitlines() != expected or run.stderr:
            raise ValueError(f'memmove {flavor}: wanted {expected}; got {run.stdout.strip()} {run.stderr.strip()}')
        return len(m.seen)

    m = Move(code)
    verdicts = [v for start in (0,*m.loops,*m.back) for v in (f'{start:x}','unsat')]
    count = check(code,verdicts)
    # All three SSE forms have the same 128-byte semantics, but the
    # instruction lengths and the register holding the cursor differ.
    back_cut, stride, back_load, back_store, back_end = {
        'velc': (0x380,0x383,0x395,0x3b9,0x3be),
        'avx2': (0x4b0,0x4b3,0x4c5,0x4e9,0x4ee),
        'sse2': (0xb0,0x121,0xcd,0xf4,0xf8),
    }[flavor]
    early_back = code[:back_load]+code[back_store:back_end]+code[back_load:back_store]+code[back_end:]
    front_cut, first, last, loaded, front_store, front_end = {
        'velc': (0x2f0,0x2f8,0x323,0x32a,0x34e,0x354),
        'avx2': (0x290,0x298,0x2c3,0x2ca,0x2ee,0x2f4),
        'sse2': (0x1f0,0x1f8,0x223,0x22a,0x255,0x25c),
    }[flavor]
    early_forward = (code[:first]+code[last:loaded]+code[front_store:front_end]
                     +code[first:last]+code[loaded:front_store]+code[front_end:])
    wrong_route = xor_byte(code,0x9a if m.sse2 else 0xa0,1)
    # A one-byte short rewind can still copy correctly. With -126 and
    # dst = src + 1 the final prefix rereads the overwritten source byte 2.
    rewind = (back_cut,xor_byte(code,stride,2),'(and (= n 129) (= cur 129) (= (- p q) 1))')
    controls = ((0,wrong_route,None), rewind,
                (back_cut,early_back,'(and (= n 129) (= cur 129) (= (- p q) 16))'),
                (front_cut,early_forward,'(and (= n 129) (= cur 0) (= (- q p) 112))'))
    for at,bad,witness in controls:
        check(bad,[f'{at:x}','sat'],at,witness)
        refuse(lambda: pin(bad,'memmove',expected_pin),'memmove canonical byte hash changed')
    print(f'memmove {flavor}: {count} decoded instructions, {len(verdicts)//2} overlap queries UNSAT; '
          'wrong direction, rewind stride and early stores SAT; hashes refused')
