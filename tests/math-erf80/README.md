Full binary80 SysV erfl and erfcl for Linux x86-64. The checked-in
x87 arithmetic body derives from licensed pinned musl ld80 erfl.c
using pinned GCC optimization/rounding flags; the actual erfl raw
exponent/significand classification key is computed by proved Rust.
The erfcl key and hardware arithmetic are tested only. Uses owned
fabsl/expl and does not narrow or link host libm. Pinned source hash
and SunPro/Moshier notices are adjacent to the owner crate.

Four native static/same-PIE configurations each agree on 480,000
raw results, x87/MXCSR state and errno. Unmodified libc-test erfl.c
and erfcl.c are silent in all four. Independent directed diagnostics
compare 3,060 outputs for each, maximum 1/5 encoding steps respectively.
This is not a global accuracy certificate or unmasked-trap claim.
