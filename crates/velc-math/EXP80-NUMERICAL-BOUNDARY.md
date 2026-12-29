# Binary80 exponentials on x86-64

The native x87 operations use the actual System V binary80 argument and return
ABI. The integer exponent decisions used by `expl` and by the shared
`exp2l` / `expm1l` range reducer are separately checked in Verus. Native
integer helpers are local symbols with no floating-point dependencies or
status changes. The x87 implementation is adapted from pinned musl 1.2.6;
its second-stage comparisons, constant loads, intermediate reduction,
arithmetic, exception effects, and stack/assembly behavior are not formally
proved. The split product in expl assumes nearest rounding for its numerical
error argument, not for the compatibility claim.

The strict gate compares raw result bits, control word, masked sticky x87 and
MXCSR flags, and errno under all four rounding directions and all three
supported x87 precision settings. The oracle uses mpmath and independent
dyadic quantization, and prints sampled error; it is not a proof or a
threshold. At PC64, sampled nearest expl and exp2l differ by at most one
adjacent representation; expm1l's error can be far larger. In directed
overflow-adjacent expl cases and at reduced PC, preserved reference errors
can also be large. Original pinned expm1l prints two known diagnostics;
strict mode keeps their exact contents and exit status. These behaviors
must not be reported as universal correct rounding.
