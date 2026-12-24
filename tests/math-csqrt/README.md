# Native csqrt and csqrtf on SysV x86-64

These Rust/SSE2 scalar implementations compose the owned hypot and sqrt
functions. Binary64 C complex components use two SSE eightbytes, and the
two binary32 fields share the low eightbyte of one XMM register. The float
algorithm widens the norm and square root to binary64 as pinned musl does.
The pinned BSD-2-Clause notice and source hashes are retained.

Verus checks the executed exceptional routing, payload-preserving signs
and binary32 field packing. The exact rational certificate bounds only
the ideal real-arithmetic overflow margin of the scaling selection.
ABI transport, SSE operations, hardware comparisons and exception effects,
and the called norm/square root are native-tested, not fully proved.

The pinned libc-test API signatures build unchanged. There are no named
upstream numerical drivers for these two functions, so our actual C99
complex driver covers the four hardware modes, sticky controls, periodic
DAZ/FTZ, raw encodings and errno across both link types. It does not cover
unmasked trap ordering.

The independent high-precision diagnostic accounts for the negative-zero
side of the negative real-axis branch cut. It reports numerical deviations
from ideal rounding, not a universal result. Loss of small parts during
prescaling and cumulative rounding can produce larger deviations with the
pinned binary64 algorithm; matching those deviations is not a claim of
mathematical correctness for the full domain.
