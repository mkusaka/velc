"""Narrow decoder for the instructions in the two emitted memcmp bodies."""
from dataclasses import dataclass


@dataclass(frozen=True)
class Mem:
    base: int
    index: int | None
    disp: int


@dataclass(frozen=True)
class Imm:
    value: int


def decode(code, at):
    pos = at

    def take(n=1, signed=False):
        nonlocal pos
        if pos + n > len(code):
            raise ValueError(f"truncated memcmp instruction at +{at:#x}")
        value = int.from_bytes(code[pos:pos+n], "little", signed=signed)
        pos += n
        return value

    prefix, rex = 0, 0
    op = take()
    while op in (0x66, 0xf3, 0x2e):
        prefix = op if op != 0x2e else prefix
        op = take()
    if 0x40 <= op <= 0x4f:
        rex, op = op, take()
    bits = 64 if rex & 8 else 16 if prefix == 0x66 else 32
    rx, xx, bx = (8 if rex & mask else 0 for mask in (4, 2, 1))

    def finish(name, size=0, *args):
        return pos, name, size, args

    def modrm(scale=1, vex=False, high_rm=0):
        raw = take()
        mode, reg, rm = raw >> 6, (raw >> 3 & 7) + rx, raw & 7
        if mode == 3:
            return reg, rm + bx + high_rm, raw >> 3 & 7
        base, index = rm, None
        if rm == 4:
            sib = take()
            base, index = sib & 7, sib >> 3 & 7
            if index == 4 and not xx:
                index = None
            elif sib >> 6:
                raise ValueError(f"unsupported SIB scale at +{at:#x}")
            else:
                index += xx
        if mode == 0 and base == 5:
            if rm == 4 or vex:
                raise ValueError(f"unsupported index-only or vector RIP address at +{at:#x}")
            return reg, Mem(-1, index, take(4, True)), raw >> 3 & 7
        disp = take(1, True)*scale if mode == 1 else take(4, True) if mode == 2 else 0
        return reg, Mem(base + bx, index, disp), raw >> 3 & 7

    if op in (0xc4, 0xc5, 0x62) and not (prefix or rex):
        extended = op == 0x62
        if op == 0xc5:
            p1 = take()
            rx = (~p1 >> 4) & 8
            m, w, high_rm = 1, 0, 0
        else:
            p0, p1 = take(), take()
            rx, xx, bx = ((~p0 >> shift) & 8 for shift in (4, 3, 2))
            m, w, high_rm = p0 & (3 if extended else 31), p1 >> 7, 0
        v = ~p1 >> 3 & 15
        pp = p1 & 3
        if extended:
            p2 = take()
            if p0 & 12 or not p1 & 4 or p2 not in (0x40, 0x48):
                raise ValueError(f"unsupported masked or shortened EVEX at +{at:#x}")
            rx |= (~p0 & 16)
            high_rm = xx * 2
            v |= (~p2 & 8)*2
            width = 64
        else:
            width = 32 if p1 & 4 else 16
        op = take()
        if not extended and (m, pp, width, v, op) == (1, 0, 16, 0, 0x77):
            return finish("vzeroupper")
        dst, src, _ = modrm(64 if extended else 1, True, high_rm)
        if op == 0x6f and (m, pp, w, v) == ((1, 2, 1, 0) if extended else (1, 2, 0, 0)):
            return finish("vload", width, dst, src)
        if (m, pp, op) in ((1, 1, 0xef), (1, 1, 0xeb), (1, 1, 0x74)):
            return finish({0xef:"vxor",0xeb:"vor",0x74:"vcmp"}[op], width, dst, v, src)
        if not extended and (m, pp, v, op) == (1, 1, 0, 0xd7):
            return finish("vmask", width, dst, src)
        if not extended and (m, pp, v, op) == (2, 1, 0, 0x17):
            return finish("vtest", width, dst, src)
        if extended and (m, pp, w, op) == (2, 1, 1, 0x27):
            return finish("kcmpq", width, dst, v, src)
        if extended and (m, pp, w, op) == (3, 1, 0, 0x3f) and take() == 4:
            return finish("kcmpne", width, dst, v, src)
        if not extended and (m, pp, w, v, width, op) == (1, 0, 0, 0, 16, 0x98):
            return finish("ktest", 16, dst, src)
        if not extended and (m, pp, w, v, width, op) == (1, 3, 1, 0, 16, 0x93):
            return finish("kmov", 64, dst, src)
        raise ValueError(f"unsupported vector opcode at +{at:#x}")

    if op == 0x90 and not rex:
        return finish("nop")
    if op == 0xc3 and not (prefix or rex):
        return finish("ret")
    if not prefix and rex in (0, 0x41) and 0x50 <= op <= 0x5f:
        return finish("push" if op < 0x58 else "pop", 64, (op & 7) + bx)
    if op in (0xe8, 0xe9, 0xeb) and not (prefix or rex):
        rel = take(1 if op == 0xeb else 4, True)
        return finish("call" if op == 0xe8 else "jmp", 0, pos + rel)
    if 0x72 <= op <= 0x77 and not (prefix or rex):
        rel = take(1, True)
        return finish("branch", 0, op & 15, pos + rel)
    if 0xb8 <= op <= 0xbf and not prefix:
        return finish("mov", bits, op-0xb8+bx, Imm(take(bits//8)))
    if op == 0x3c and not (prefix or rex):
        return finish("cmp", 8, 0, Imm(take()))
    if op in (0x35, 0x0d) and not prefix:
        return finish("xor" if op == 0x35 else "or", bits, 0, Imm(take(4, True)))
    if op == 0x0f:
        ext = take()
        if 0x82 <= ext <= 0x87 and not (prefix or rex):
            rel = take(4, True)
            return finish("branch", 0, ext & 15, pos + rel)
        reg, rm, digit = modrm()
        if ext == 0x1f and digit == 0 and isinstance(rm, Mem):
            return finish("nop")
        if ext in (0xb6, 0xb7) and not prefix:
            if ext == 0xb6 and not rex and isinstance(rm, int) and rm >= 4:
                raise ValueError("high-byte source not implemented")
            return finish("zx", bits, reg, rm, 8 if ext == 0xb6 else 16)
        if ext == 0x94 and digit == 0 and not prefix and isinstance(rm, int) and (rex or rm < 4):
            return finish("sete", 8, rm)
        if ext == 0xbc and prefix == 0xf3 and bits in (32, 64):
            return finish("tzcnt", bits, reg, rm)
        if ext == 0x6f and prefix == 0xf3:
            return finish("vload", 16, reg, rm)
        if ext in (0x74, 0xd7) and prefix == 0x66:
            return finish("vcmp", 16, reg, reg, rm) if ext == 0x74 else finish("vmask", 16, reg, rm)
        raise ValueError(f"unsupported opcode 0f {ext:02x} at +{at:#x}")
    if op in (0x8b,0x89,0x8d,0x01,0x29,0x31,0x33,0x39,0x38,0x84,0x09,0x21,0x81,0x83,0xf7,0xc1):
        reg, rm, digit = modrm()
        if op in (0x8b,0x89):
            return finish("mov", bits, *( (reg,rm) if op==0x8b else (rm,reg)))
        if op == 0x8d and bits == 64 and isinstance(rm, Mem):
            return finish("lea", bits, reg, rm)
        if op == 0x33:
            return finish("xor", bits, reg, rm)
        if op in (0x01,0x29,0x31,0x39,0x38,0x84,0x09,0x21):
            if op in (0x38,0x84) and not rex and (reg>=4 or isinstance(rm, int) and rm>=4):
                raise ValueError("high-byte ALU register not implemented")
            names={0x01:"add",0x29:"sub",0x31:"xor",0x39:"cmp",0x38:"cmp",0x84:"test",0x09:"or",0x21:"and"}
            return finish(names[op],8 if op in (0x38,0x84) else bits,rm,reg)
        if op in (0x81,0x83) and digit in (0,1,5,6,7):
            return finish({0:"add",1:"or",5:"sub",6:"xor",7:"cmp"}[digit],bits,rm,Imm(take(bits//8 if bits<32 else 4,True) if op==0x81 else take(1,True)))
        if op==0xf7 and digit==2:
            return finish("not",bits,rm)
        if op==0xc1 and digit in (4,5):
            return finish("shl" if digit==4 else "shr",bits,rm,Imm(take()))
    raise ValueError(f"unsupported memcmp opcode {op:#x} at +{at:#x}")