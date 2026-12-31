"""Decode the three variadic frames and compare them with the C ABI cursor."""
import struct

from exec_variadic import signed
from strlen_x86 import bv

X86_ARGS = (7, 6, 2, 1, 8, 9)


def require(ok):
    if not ok:
        raise ValueError('unknown stdio variadic instruction')


def x86(code, narrow):
    at = 0
    stores = []

    def take(n):
        nonlocal at
        out = code[at:at+n]
        require(len(out) == n)
        at += n
        return out

    def imm(n):
        return int.from_bytes(take(n), 'little', signed=True)

    def stack_op(op, size, ext=None):
        rex = take(1)[0] if size == 8 else 0
        if size == 8:
            require(rex in (0x48, 0x4c))
        require(take(len(op)) == op)
        mod, sib = take(2)
        require(mod & 0xc7 in (4, 0x44, 0x84) and sib == 0x24)
        reg = (mod >> 3 & 7) + (8 if rex & 4 else 0)
        require(ext is None or reg == ext)
        return imm({0: 0, 1: 1, 2: 4}[mod >> 6]), reg

    def change(op):
        require(take(3) == bytes((0x48, 0x83 if narrow else 0x81, op)))
        return imm(1 if narrow else 4)

    alloc = change(0xec)
    # Number of spill instructions is a property of the body, not its ABI.
    gprs = (len(code)-50)//5 if narrow else 6
    for _ in range(gprs):
        pos, reg = stack_op(b'\x89', 8)
        stores.append((pos, 8, f'r{reg}'))
    if not narrow:
        for _ in range(8):
            pos, reg = stack_op(b'\x0f\x29', 16)
            stores.append((pos, 16, f'v{reg}'))
    for _ in range(2):
        pos, _ = stack_op(b'\xc7', 4, 0)
        stores.append((pos, 4, imm(4)))
    overflow, _ = stack_op(b'\x8d', 8, 0)
    pos, _ = stack_op(b'\x89', 8, 0)
    stores.append((pos, 8, ('frame', overflow)))
    pos, _ = stack_op(b'\x89', 8, 4)
    stores.append((pos, 8, ('frame', 0)))
    ap, arg = stack_op(b'\x8d', 8)
    require(take(5) == b'\xe8' + bytes(4))
    release = change(0xc4)
    require(take(1) == b'\xc3' and at == len(code))
    return alloc, release, stores, ap, arg, ()


def arm(code):
    ins = iter(struct.unpack('<21I', code))
    stores = []

    def word(op, mask=0xffffffff):
        val = next(ins)
        require(val & mask == op)
        return val

    def pair(op, width):
        val = word(op, 0xffc003e0)
        return signed(val >> 15 & 127, 7)*width, val & 31, val >> 10 & 31

    def add():
        val = word(0x910003e0, 0xffc003e0)
        return val >> 10 & 4095, val & 31

    def movn(reg):
        return -(word(0x12800000 | reg, 0xffe0001f) >> 5 & 65535)-1

    pre, fp, lr = pair(0xa98003e0, 8)
    stores.extend(((0, 8, f'r{fp}'), (8, 8, f'r{lr}')))
    word(0x910003fd)  # x29 is the frame register until the paired restore.
    for op, width, kind in ((0xa90003e0, 8, 'r'), (0xad0003e0, 16, 'v')):
        for _ in range(4):
            at, a, b = pair(op, width)
            require(max(a, b) < 8)  # These instructions only source argument registers.
            stores.extend(((at, width, f'{kind}{a}'), (at+width, width, f'{kind}{b}')))
    stk, r = add()
    vr, s = add()
    require((r, s) == (9, 10))
    at, a, b = pair(0xa90003e0, 8)
    require((a, b) == (9, 10))
    stores.extend(((at, 8, ('frame', stk)), (at+8, 8, ('frame', vr))))
    go, vo = movn(11), movn(12)
    at = word(0xf90003e9, 0xffc003ff) >> 10 & 4095
    stores.append((at*8, 8, ('frame', stk)))
    at, a, b = pair(0x290003e0, 4)
    require((a, b) == (11, 12))
    stores.extend(((at, 4, go), (at+4, 4, vo)))
    ap, arg = add()
    word(0x94000000)
    release, fp, lr = pair(0xa8c003e0, 8)
    word(0xd65f03c0)
    return -pre, release, stores, ap, arg, (fp, lr)


def query(arch, code, named, narrow, clause=None):
    x = arch == 'x86_64'
    alloc, release, stores, ap, arg, restore = x86(code, narrow) if x else arm(code)
    frame = f'(bvsub sp {bv(alloc)})'
    addr = lambda off: f'(bvadd {frame} {bv(off)})'
    vals = {(p, n): v for p, n, v in stores}
    failures = []

    def fails(reason, expression):
        failures.append((reason, expression))

    def check(reason, actual, expected):
        fails(reason, f'(distinct {actual} {expected})')

    def value(reason, at, width, expected):
        got = vals.get((at, width), f'absent{width}')
        if isinstance(got, tuple):
            got = addr(got[1])
        elif isinstance(got, int):
            got = bv(got % (1 << (8*width)), width*8)
        check(reason, got, expected)

    def number(at, width):
        v = vals.get((at, width), None)
        require(isinstance(v, int))
        return v

    def pointer(at):
        v = vals.get((at, 8), None)
        require(isinstance(v, tuple))
        return v[1]

    check('restore', addr(release), 'sp')
    check('call alignment', f'((_ extract 3 0) {frame})', '#x0')
    check('cursor argument', bv(arg), bv(X86_ARGS[named] if x else named))
    check('cursor alignment', bv(ap % 8), bv(0))
    if x:
        gp, base = number(ap, 4), pointer(ap+16)
        value('overflow pointer', ap+8, 8, '(bvadd sp (_ bv8 64))')
        check('GP offset', bv(gp), bv(named*8))
        spills = [(-8, 8, 'call-return'), *stores]
        for i, r in enumerate(X86_ARGS[named:]):
            value('GP spill', base+gp+8*i, 8, f'r{r}')
        vf = number(ap+4, 4)
        # Narrow scanf ignores this implementation literal; it is not a SysV offset.
        if narrow:
            check('implementation FP literal', bv(vf), bv(304))
        else:
            check('FP offset', bv(vf), bv(48))
            for i in range(8):
                value('vector spill', base+vf+16*i, 16, f'v{i}')
    else:
        value('overflow pointer', ap, 8, 'sp')
        gtop, vtop, gp, vf = pointer(ap+8), pointer(ap+16), number(ap+24, 4), number(ap+28, 4)
        check('GP offset', bv(gp), bv((named-8)*8))
        check('FP offset', bv(vf), bv(-128))
        for i, r in enumerate(range(named, 8)):
            value('GP spill', gtop+gp+8*i, 8, f'r{r}')
        for i in range(8):
            value('vector spill', vtop+vf+16*i, 16, f'v{i}')
        spills = stores
        value('restore', 0, 8, 'r29')
        value('restore', 8, 8, 'r30')
        check('restore', bv(restore[0]), bv(29))
        check('restore', bv(restore[1]), bv(30))

    # Include CALL's pushed word, but not the incoming return slot above the frame.
    extent = (96 if narrow else 224) if x else 240
    # Once each relative interval lies in [-extent, 0], sp >= extent
    # makes translation to physical addresses nonwrapping and order-preserving.
    for at, width, _ in stores:
        fails('frame', str(not 0 <= at < at+width <= alloc).lower())
    for at, width, _ in spills:
        fails('frame', str(not -extent <= at-alloc < at+width-alloc <= 0).lower())
        check('frame', bv(at % width), bv(0))
    ordered = sorted(spills, key=lambda store: store[0])
    for (at, w, _), (nxt, _, _) in zip(ordered, ordered[1:]):
        fails('frame', str(at+w > nxt).lower())
    checks = [expr for reason, expr in failures if clause is None or reason == clause]
    require(clause == 'entry' or checks)
    decls = [(f'r{r}', 64) for r in range(32)] + [(f'v{v}', 128) for v in range(8)]
    decls += [('sp', 64), ('absent8', 64), ('absent16', 128)]
    return '\n'.join(('(set-logic QF_BV)',
        *(f'(declare-const {reg} (_ BitVec {width}))' for reg, width in decls),
        f'(assert (= ((_ extract 3 0) sp) {"#x8" if x else "#x0"}))',
        f'(assert (bvuge sp {bv(extent)}))',
        *(['(assert (bvugt (bvadd sp (_ bv8 64)) sp))'] if x else []),
        *([f'(assert (or {" ".join(checks)}))'] if checks else []), '(check-sat)'))