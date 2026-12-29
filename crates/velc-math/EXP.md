# Native Rust port of the pinned binary64 exp

MIT sources: musl v1.2.6, commit
9fa28ece75d8a2191de7c5bb53bed224c5947417, `src/math/exp.c` and
`exp_data.c` (Copyright (c) 2018, Arm Limited), `exp_data.h`, and
`__math_{xflow,oflow,uflow}.c`. See `LICENSE-EXP-MIT`.
Rust implements the algorithm and its 256 table words directly; the
production object does not link to or forward to musl or another libc.
The arithmetic uses deliberate scalar SSE2 operations in the pinned
non-FMA operation order so dynamic rounding and status are not optimized
away by Rust or LLVM.

Verus checks the executable exponent-class routes, table address bounds
and wrapping bit construction, and the early overflow/subnormal scaling
route. The FP polynomial error and correctly rounded exp are not proved;
constant provenance, floating representation and raw SSE2 rounding,
flags, and comparison semantics are trust boundaries. Neither traps nor
long double are covered. With masked traps, the test exhaustively samples
all four rounding directions with both usual and DAZ+FTZ environments.
This is finite differential evidence, not a proof of bit identity for
all binary64 inputs.

`bash check.sh` builds a verified byte-identical ordinary object and
compares 26,156 candidate/pinned-musl/host glibc records plus the 180-digit
mpmath diagnostic. `bash strict.sh` tests 257,504 held-out actual static
and candidate-owned shared calls; returns, x87/MXCSR state and preseeded
errno match the pinned musl, with zero discrepancies. Inputs include NaN,
signed-zero, raw binary64 words, underflow/overflow neighbors, and
preseeded flag combinations. The mpmath diagnostic agrees with both
candidate and reference in the same cases; the pinned musl itself is not
always correctly rounded. No claim of stronger result or generic glibc
identity is made.

`bench.c` uses seven paired rounds on CPU 4 with owner-checked DSO
calls. Observed medians (velc/reference, ns/call): [-1,1] 3.98/3.14
against pinned musl and 3.86/9.54 against host glibc; [-700,700]
4.72/4.68 against musl and 4.36/6.40 against glibc. These are scoped hot
VM tests, not a general speed or parity claim. Build it for each
matching runtime with `-O3 -fno-builtin`; raw CSV and `bench.txt`
retain the sampled results.

`apply.py CHECKOUT --write-reviewed-pins` applies the standalone
translation, scoped pin/ABI/proof ledgers and regressions to a
separate checkout with the existing sqrt integration. Without the
pin flag, it writes a candidate pin preview and does not approve
unrelated changes. The generated proof-fail test changes actual tiny
input dispatch and must produce no object.
