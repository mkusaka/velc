# Native C99 complex logarithms
These functions compose the already-owned magnitude, argument and real log
in pinned musl 1.2.6's order. Verus checks output field order and exact raw
result transport (including preservation of signed phase zero); it does
not model arithmetic operations or ABI transport hardware. The same C99
complex application object exercises owned static and PIE with all rounding
modes, sticky flags, DAZ/FTZ and NaN payloads.

The separate high-precision diagnostic accounts for the principal branch
cut using the sign of the imaginary input, including negative zero. It
reports discrepancies from mathematical complex log, not from musl.
Pinned magnitude can overflow or underflow before taking the logarithm:
the sampled real outputs contain 171 infinities even though both inputs
are finite and not simultaneously zero. The real component also loses
accuracy near unit magnitude when the computed magnitude rounds to one.
Sampled phase results differ by at most two adjacent representations.
No full-domain correct rounding or general cross-libc equivalence is claimed.
