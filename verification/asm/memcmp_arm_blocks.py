#!/usr/bin/env python3
"""Bit-vector refinements for the decoded AArch64 memcmp block kernels."""

import struct

STARTS = {
    16: (0x124, 0x134, 9, 10, 9),
    64: (0x29C, 0x2F0, 10, 11, 10),
    128: (0x70, 0xF0, 10, 11, 10),
}


def extract(v, hi, lo):
    return f"((_ extract {hi} {lo}) {v})"


def pack(vals):
    out, *tail = vals
    for lane in tail:
        out = f"(concat {lane} {out})"
    return out


def bv(n, bits):
    return f"(_ bv{n} {bits})"


def mask_constant(words):
    value = 0
    for i, at in enumerate(range(0x278, 0x288, 4)):
        w = words[at // 4]
        if w & 0xFF80001F != (0xD2800000 if i == 0 else 0xF2800000) | 9:
            raise ValueError(f"unsupported 64-byte mask constant opcode at +{at:#x}")
        shift = (w >> 21 & 3) * 16
        value = value & ~(0xFFFF << shift) | (w >> 5 & 0xFFFF) << shift
    return value


def query(code, size):
    words = tuple(w for (w,) in struct.iter_unpack("<I", code))
    first, last, p, q, result = STARTS[size]
    body = ["(set-logic QF_BV)"]
    body += [
        f"(declare-const {s}{i} (_ BitVec 8))" for s in ("a", "b") for i in range(size)
    ]
    vals = {}
    output = None

    def set_vector(reg, lanes):
        body.append(
            f"(define-fun v{len(body)} () (_ BitVec {8*len(lanes)}) {pack(lanes)})"
        )
        vals[reg] = [
            extract(f"v{len(body)-1}", 8 * i + 7, 8 * i) for i in range(len(lanes))
        ]

    if size == 64:
        mask = mask_constant(words)

    for pc in range(first, last + 4, 4):
        w = words[pc // 4]
        d, n, m = w & 31, w >> 5 & 31, w >> 16 & 31
        opcode = w & 0xFFE0FC00
        if w & 0xFFC00000 == 0x3DC00000:
            base = {p: "a", q: "b"}[n]
            offset = (w >> 10 & 0xFFF) * 16
            if offset >= size:
                raise ValueError("kernel LDR exceeds its block")
            vals[d] = [f"{base}{offset+i}" for i in range(16)]
        elif opcode in (0x6E201C00, 0x4EA01C00, 0x4E201C00, 0x6E208C00):
            a, b = vals[n], vals[m]
            f = {0x6E201C00: "bvxor", 0x4EA01C00: "bvor", 0x4E201C00: "bvand"}.get(
                opcode
            )
            set_vector(
                d,
                [
                    f"({f} {x} {y})" if f else f"(ite (= {x} {y}) #xff #x00)"
                    for x, y in zip(a, b, strict=True)
                ],
            )
        elif opcode == 0x4E20BC00:  # ADDP V.16B, adjacent pairs of each source in order
            set_vector(
                d,
                [
                    f"(bvadd {v[i]} {v[i+1]})"
                    for v in (vals[n], vals[m])
                    for i in range(0, 16, 2)
                ],
            )
        elif w & 0xFFFFFC00 == 0x4E080C00 and n == 9 and size == 64:  # DUP V.2D, X9
            vals[d] = [f"#x{mask>>(8*i)&255:02x}" for i in range(8)] * 2
        elif w & 0xFF80FC00 == 0x0F008400:  # SHRN V.8B, V.8H,#imm
            shift = 16 - (w >> 16 & 127)
            if not 1 <= shift <= 8:
                raise ValueError("unexpected SHRN width or shift")
            v = vals[n]
            set_vector(
                d,
                [
                    extract(f"(concat {v[i+1]} {v[i]})", shift + 7, shift)
                    for i in range(0, 16, 2)
                ],
            )
        elif (
            opcode == 0x6EA0A400
        ):  # UMAXP V.4S: unsigned max for each adjacent 32-bit pair
            pairs = [
                (pack(v[i : i + 4]), pack(v[i + 4 : i + 8]))
                for v in (vals[n], vals[m])
                for i in (0, 8)
            ]
            parts = [f"(ite (bvugt {a} {b}) {a} {b})" for a, b in pairs]
            set_vector(
                d, [extract(part, 8 * i + 7, 8 * i) for part in parts for i in range(4)]
            )
        elif w & 0xFFFFFC00 == 0x9E660000 and d == result and pc == last:  # FMOV Xd,Dn
            output = pack(vals[n][:8])
        else:
            raise ValueError(
                f"unsupported {size}-byte comparison kernel {w:08x} at +{pc:#x}"
            )
    if output is None:
        raise ValueError("missing comparison kernel result")
    tests = [f"(= a{i} b{i})" for i in range(size)]
    if size == 128:
        truth = f"(= {output} {bv(0,64)})"
        want = f'(and {" ".join(tests)})'
    else:
        width = 4 if size == 16 else 1
        truth = output
        want = pack(
            [f"(ite {t} {bv((1<<width)-1,width)} {bv(0,width)})" for t in tests]
        )
    body += [f"(assert (distinct {truth} {want}))", "(check-sat)"]
    return "\n".join(body)


def bit_index_query(lanes, stride, sentinel=1 << 16):
    """RBIT/CLZ supplies the first marked byte (or the exact equality sentinel)."""
    size = lanes * stride
    width = max(size, 32) if stride == 8 else 64
    setup = ["(set-logic QF_BV)", f"(declare-const data (_ BitVec {size}))"]
    if size != width:
        word = f"(bvor ((_ zero_extend {width-size}) data) {bv(sentinel, width)})"
    else:
        word = "data"
    setup += [
        f"(define-fun word () (_ BitVec {width}) {word})",
        f"(define-fun reversed () (_ BitVec {width}) {pack([extract('word', i, i) for i in reversed(range(width))])})",
    ]
    # CLZ is the index of the first one from the most significant bit, or width when zero.
    clz = bv(width, width)
    for i in reversed(range(width)):
        bit = extract("reversed", width - i - 1, width - i - 1)
        clz = f"(ite (= {bit} #b1) {bv(i,width)} {clz})"
    count = bv(size if stride != 8 else lanes, width)
    for i in reversed(range(lanes)):
        lane = extract("data", stride * i + stride - 1, stride * i)
        if stride == 4:
            setup.append(f"(assert (or (= {lane} #x0) (= {lane} #xf)))")
        answer = i if stride == 8 else stride * i
        count = f"(ite (distinct {lane} {bv(0,stride)}) {bv(answer,width)} {count})"
    actual = f"(bvlshr {clz} {bv(3,width)})" if stride == 8 else clz
    return "\n".join([*setup, f"(assert (distinct {actual} {count}))", "(check-sat)"])
