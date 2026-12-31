"""Bit-vector summaries of the straight-line x86-64 memcmp blocks."""
from dataclasses import dataclass

from memcmp_x86_decode import Imm, Mem
from strlen_x86 import bv


@dataclass(frozen=True)
class Block:
    end: int
    length: int
    cursor: int
    result: int | None  # GPR containing the mask, or ZF
    equal_flag: bool = False


BLOCKS = {
    "dispatch": {
        0x050: Block(0x0a1, 128, 1, None),
        0x0d2: Block(0x10b, 128, 1, None),
        0x132: Block(0x251, 128, 1, None, True),
        0x280: Block(0x2b3, 64, 1, 8),
        0x2e0: Block(0x2fa, 64, 1, 0),
        0x320: Block(0x3bd, 64, 1, 10),
        0x3fc: Block(0x41c, 16, 1, 0),
    },
    "sse2": {
        0x020: Block(0x144, 128, 0, None, True),
        0x170: Block(0x20f, 64, 0, 10),
        0x24c: Block(0x26d, 16, 0, 1),
    },
}


@dataclass(frozen=True)
class Pointer:
    side: str
    off: int


@dataclass(frozen=True)
class Bits:
    value: str
    width: int


def extract(x, high, low):
    return f"((_ extract {high} {low}) {x})"


def pack(parts):
    # The first element is the least significant byte/lane/bit.
    result, *tail = parts
    for x in tail:
        result = f"(concat {x} {result})"
    return result


def low(x, width):
    return x.value if width == x.width else extract(x.value, width-1, 0)


def query(insns, at, block):
    decls = ["(set-logic QF_BV)"]
    decls += [f"(declare-const {side}{i} (_ BitVec 8))" for side in ('a', 'b') for i in range(block.length)]
    regs = {7: Pointer('a', 0), 6: Pointer('b', 0), block.cursor: 0}
    vecs, masks = {}, {}
    touched = set()
    zf = None

    def term(x, width):
        n = f"t{len(decls)}"
        decls.append(f"(define-fun {n} () {'Bool' if width == 0 else f'(_ BitVec {width})'} {x})")
        return Bits(n, width)

    def address(m):
        if not isinstance(m, Mem) or not isinstance(regs.get(m.base), Pointer):
            raise ValueError("vector block load is not relative to an input")
        ptr = regs[m.base]
        n = regs.get(m.index, 0) if m.index is not None else 0
        if not isinstance(n, int):
            raise ValueError("vector block index is not a static offset")
        return Pointer(ptr.side, ptr.off + n + m.disp)

    def vector(src, width):
        if isinstance(src, int):
            result = vecs[src]
            if result.width != width*8:
                raise ValueError("wrong SIMD operand width")
            return result.value
        ptr = address(src)
        if not 0 <= ptr.off <= ptr.off+width <= block.length:
            raise ValueError("vector load exceeds checked block")
        return pack([f"{ptr.side}{ptr.off+i}" for i in range(width)])

    def integer(arg, width):
        val = arg.value if isinstance(arg, Imm) else regs[arg]
        if isinstance(val, int):
            return bv(val, width)
        if isinstance(val, Bits) and val.width >= width:
            return low(val, width)
        raise ValueError("unsupported wide read of a partial mask register")

    def greg(dest, expr, width):
        touched.add(dest)
        if width == 32:
            regs[dest] = term(f"((_ zero_extend 32) {expr})", 64)
        else:
            regs[dest] = term(expr, width)

    def vecreg(dest, expr, width):
        vecs[dest] = term(expr, width*8)

    while at < block.end:
        after, op, width, args = insns[at]
        at = after
        if op == 'lea':
            d, src = args
            regs[d] = address(src)
            touched.add(d)
        elif op == 'add' and width == 64 and isinstance(regs.get(args[0]), Pointer) and isinstance(args[1], Imm):
            d, delta = args
            old = regs[d]
            regs[d] = Pointer(old.side, old.off+delta.value)
            touched.add(d)
        elif op == 'vload':
            d, src = args
            vecreg(d, vector(src, width), width)
        elif op in ('vcmp','vxor','vor'):
            d, a, b = args
            left, right = vector(a, width), vector(b, width)
            if op == 'vcmp':
                a_bytes = [extract(left, 8*i+7, 8*i) for i in range(width)]
                b_bytes = [extract(right, 8*i+7, 8*i) for i in range(width)]
                expr = pack([f"(ite (= {a} {b}) #xff #x00)" for a,b in zip(a_bytes,b_bytes)])
            else:
                expr = f"({'bvxor' if op == 'vxor' else 'bvor'} {left} {right})"
            vecreg(d, expr, width)
        elif op == 'vmask':
            d, src = args
            v = vector(src, width)
            expr = pack([extract(v, i*8+7, i*8+7) for i in range(width)])
            greg(d, expr if width == 32 else f"((_ zero_extend {32-width}) {expr})", 32)
        elif op == 'vtest':
            a,b = args
            zf = term(f"(= (bvand {vector(a,width)} {vector(b,width)}) {bv(0,width*8)})", 0).value
        elif op in ('kcmpq','kcmpne'):
            d,a,b = args
            a,b = vector(a,width),vector(b,width)
            lane = 64 if op == 'kcmpq' else 8
            bits = []
            for i in range(width*8//lane):
                x,y = (extract(v, lane*i+lane-1, lane*i) for v in (a,b))
                condition = (f"(distinct (bvand {x} {y}) {bv(0,lane)})" if op == 'kcmpq' else f"(distinct {x} {y})")
                bits.append(f"(ite {condition} #b1 #b0)")
            value = pack(bits)
            masks[d] = term(value if len(bits) == 64 else f"((_ zero_extend {64-len(bits)}) {value})", 64)
        elif op == 'ktest':
            a,b = (low(masks[k], width) for k in args)
            zf = term(f"(= (bvor {a} {b}) {bv(0,width)})", 0).value
        elif op == 'kmov':
            greg(args[0], low(masks[args[1]], width), width)
        elif op == 'vzeroupper':
            vecs.clear()  # no later use of the clobbered vector temporaries in these blocks
        elif op == 'sete' and zf:
            greg(args[0], f"(ite {zf} #x01 #x00)", 8)
        elif op == 'zx':
            d,src,small = args
            greg(d, f"((_ zero_extend {width-small}) {integer(src,small)})", width)
        elif op == 'not':
            d, = args
            greg(d, f"(bvnot {integer(d,width)})", width)
        elif op in ('and','or','xor','shl','mov','cmp','test'):
            d,src = args
            b = integer(src,width)
            if op == 'mov':
                greg(d,b,width)
            else:
                a = integer(d,width)
                if op == 'cmp':
                    zf = term(f"(= {a} {b})", 0).value
                elif op == 'test':
                    zf = term(f"(= (bvand {a} {b}) {bv(0,width)})", 0).value
                else:
                    # Every immediate shift here is below its operand width.
                    if op == 'shl' and not (isinstance(src, Imm) and 0 <= src.value < width):
                        raise ValueError("unsupported SIMD mask shift")
                    greg(d, f"(bv{op} {a} {b})", width)
        else:
            raise ValueError(f"unsupported {op} inside memcmp block through +{at:#x}")
        if op not in ('cmp','test','vtest','ktest','lea','vload','vcmp','vmask','vzeroupper','vor','vxor',
                      'kcmpq','kcmpne','kmov','sete','zx','mov','not'):
            zf = None  # AND/OR, ADD and shifts are followed by a fresh comparison.
    if at != block.end:
        raise ValueError("memcmp block boundary splits an instruction")
    matches = [f"(= a{i} b{i})" for i in range(block.length)]
    if block.result is None:
        if zf is None:
            raise ValueError("missing final vector-block zero flag")
        want = f"(and {' '.join(matches)})"
        if not block.equal_flag:
            want = f"(not {want})"
        actual = zf
    else:
        want = pack([f"(ite {eq} #b0 #b1)" for eq in matches])
        if block.length == 16:
            want = f"(concat #xffff {want})"  # inversion of the zero-extended 16-bit mask; guarantees a sentinel
        actual = integer(block.result, 64 if block.length==64 else 32)
    decls += [f"(assert (distinct {actual} {want}))", "(check-sat)"]
    return "\n".join(decls), touched


def scalar_query(wrong=False):
    """Check little-endian XOR and trailing-bit-to-byte projection."""
    smt = ['(set-logic QF_BV)']
    for size in (2, 4, 8):
        width = 32 if size < 8 else 64
        names = [f'{side}{size}' for side in ('a', 'b')]
        smt += [f'(declare-const {n} (_ BitVec {size*8}))' for n in names]
        a, b = names
        word, data = f'word{size}', f'data{size}'
        smt.append(f'(define-fun {data} () (_ BitVec {size*8}) (bvxor {a} {b}))')
        order = reversed(range(size)) if wrong else range(size)
        packed = pack([extract(data, 8*i+7, 8*i) for i in order])
        value = f'(concat #x0001 {packed})' if size == 2 else packed
        smt.append(f'(define-fun {word} () (_ BitVec {width}) {value})')
        count = bv(width, width)
        for i in reversed(range(width)):
            count = f'(ite (= {extract(word, i, i)} #b1) {bv(i,width)} {count})'
        first_byte = bv(size, width)
        for i in reversed(range(size)):
            x, y = [extract(n, 8*i+7, 8*i) for n in names]
            first_byte = f'(ite (= {x} {y}) {first_byte} {bv(i,width)})'
        smt += ['(push 1)', f'(assert (distinct (bvlshr {count} {bv(3,width)}) {first_byte}))',
                '(check-sat)', '(pop 1)']
    return '\n'.join(smt)