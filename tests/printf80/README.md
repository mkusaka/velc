# Narrow binary80 hexadecimal formatting
True SysV stack-only long double payload (never downcast), case,
signed zero, finite normals/subnormals, canonical Inf/NaN, rounding
and padding. Hexadecimal precision up to 4096, like existing narrow
floating code. For decimal formatting, see decimal-README.md. Positional arguments, noncanonical pseudo
encodings, non-default x87 precision and unmasked traps are not claimed.
The formatter reads two fields, not indeterminate padding. Its use
of x87 flags never changes the control word. A valid variadic list,
stack pointer provenance and machine fenv effects are trusted.
The executed slot alignment, precision-discard mapping, signed
tie-to-even rounding and exponent mapping have linked contracts.
The pinned musl spelling starts 0x1... rather than glibc spelling.
Guarded snprintf/vsnprintf include GP/SSE/overflow interleaving.
The same C object drives reference, native static and owned PIE.
Untouched upstream snprintf is separately replayed.
