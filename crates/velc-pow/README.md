# Native binary64 pow (Linux x86-64)
A Rust port of the scalar, non-FMA Arm binary64 pow strategy in pinned
musl v1.2.6 (commit 9fa28ece75d8a2191de7c5bb53bed224c5947417),
src/math/pow.c, pow_data.c, exp_data.c, and the arithmetic xflow pattern.
Copyright (c) 2018, Arm Limited. MIT; full notice below and in the
integrated THIRD_PARTY_NOTICES.md. Table generation reads only that local
source and is deterministic. No native function, reference C object, MPFR,
or host libc is linked into the implementation.

SSE2 instructions read the live rounding mode and set actual sticky status;
require the ordinary x86-64 FP ABI with DAZ/FTZ disabled. Pinned musl uses
WANT_SNAN=0: the zero-exponent and +1-base identities precede even signaling
NaNs; other signaling operations go through hardware. errno is preserved
in observed native behavior. No unmasked-exception delivery or alternative
FP environment is claimed.

Verus checks actual parity, exceptional operand routing, sign choice,
reduction/index bounds and exponent partitions. It does not prove the
log/exp polynomial error theorem or instruction-level FP/flags. Exact
pinned differential recorded 130000 paired complete rows (bits, flags,
errno, all four modes, sticky, plus special and random values). Independent
MPFR 4.2.2 at 256 bits checked 12960 finite nonzero selected outputs; all
within one representable step of the oracle, not always correctly rounded.
MPFR is test-only; its finite precision and sampled population are not a
global theorem. Changing fractional-exponent parity rejects before object
generation.

Copyright (c) 2018, Arm Limited.

Permission is hereby granted, free of charge, to any person obtaining a
copy of this software and associated documentation files (the "Software"),
to deal in the Software without restriction, including without limitation
the rights to use, copy, modify, merge, publish, distribute, sublicense,
and/or sell copies of the Software, and to permit persons to whom the
Software is furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in
all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS
OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL
THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN
THE SOFTWARE.
