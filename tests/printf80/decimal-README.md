# Native narrow binary80 decimal formatting
This increment adds %Lf/%LF, %Le/%LE and %Lg/%LG with the existing SysV
x86_64 argument reader and stdio sink; %La/%LA remain on the hex route.
The coefficient is exact: for negative binary shifts it multiplies the
unsigned significand by 5^(-shift) and places the decimal point accordingly;
for positive shifts it multiplies by 2^shift. Both use only unsigned
base-one-billion limbs and checked array access. The live 1284-limb
workspace is 5136 bytes: 2^64 < 10^20, 5^10 < 10^7 and a negative shift
has magnitude at most 16445, so the coefficient has at most 11532 decimal
digits (1282 limbs), allowing an additional carry. A positive shift is at
most 16320, and 2^3 < 10 gives a substantially lower bound. Zero padding
streams to the C sink instead of being allocated. Result lengths, varargs
and stream widths use existing stdio limits. Precision larger than
2,147,478,646 is conservatively rejected; positional formats, noncanonical
encodings, custom x87 precision and unmasked traps are not claimed.
Sticky inexact models both discard/rounding and initial normalized-seed
truncation; the actual x87 exception instruction remains trusted.
Verus checks live shifted-limb arithmetic, decimal exponent/cut/carry
selection, notation and x87 seed predicate. Complete limb-fold and end-to-end
C pointer/variadic/I/O obligations are not machine-proved. Guarded same-object
differentials check 46,080 cases plus 308 deep full-result cases, up to 12,000
precision, actual 16 KiB pthread stacks with guard pages, finite and special
values, all four rounding directions, exception flags and errno, widths and
output sentinels. These are pinned musl tests, not a proof of all libc behavior.
No performance win is claimed; extreme exponents deliberately compute the
complete coefficient and may be slower than a precision-limited implementation.

The guarded 16 KiB thread also replays mixed GP/SSE/binary80 positional
fields in snprintf, swprintf and an actual wide FILE backed by its private
pipe, plus matching deep precision in narrow and wide buffers. The
formatter reserves binary80 decimal limbs and the hex/binary64 byte
representation on mutually exclusive call paths. The binary64 renderer
writes into a single caller-owned representation slot rather than returning
a large value by copy. Keep this frame boundary when changing the dispatcher.
