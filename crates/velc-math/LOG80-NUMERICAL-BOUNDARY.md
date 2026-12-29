# Binary80 logarithms on x86-64

The thin native assembly implements Linux SysV argument/return conventions and
invokes the same x87 instructions and constant loads as pinned musl 1.2.6.
Only `log1pl` needs an actual software decision. The Rust predicate used by the
assembly verifies the exact unsigned threshold with the sign ignored, plus
the upper bounds on the encoded exponent/significand prefix when selected.
For normal inputs in this branch, at the top exponent the 64-bit significand
is below 0x9401000000000000. This implies |x| < 0x9401 / 2^17 < 29/100;
smaller exponents and subnormals can only decrease the bound. This is a strict
subset of the x87 FYL2XP1 supported interval
[-1+sqrt(1/2), -1+sqrt(2)], since (71/100)^2 > 1/2 and (129/100)^2 < 2.
The region statement assumes canonical finite binary80 encodings, not
unsupported/pseudo encodings (those are compared natively).

FYL2X and FYL2XP1 arithmetic, loads, status effects, SysV stack transport,
and instruction semantics are trusted—not verified by the Rust predicate.
Masked-exception tests capture pre-existing status as well as all four
rounding directions and all three normal x87 precision settings. Unmasked
traps are not part of this gate. The independent high-precision diagnostic
counts deviations rather than asserting universal correct rounding; at PC64
the sampled nearest results were at most one adjacent encoding away, and
directed results at most two. Nondefault x87 precision can affect FADD
before FYL2X in `log1pl` and materially worsen its error. The strict musl
differential preserves this hardware behavior rather than hiding it.
