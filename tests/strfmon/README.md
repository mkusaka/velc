The two SysV AMD64 monetary entry points use the existing real va_list
and native fixed decimal renderer, including pinned musl floating
exception behavior. C/POSIX/C.UTF-8 share no monetary grouping or
currency symbol; options ignored by pinned musl remain ignored. Buffers
with only literals may remain unterminated, as they do on pinned musl.
On malformed format syntax or unsupported overflowing dimensions the
implementation fails closed; no parity is claimed in those cases.
Formatting uses no allocation proportional to requested precision: after
1074 exact fractional digits a binary64 number can only append zeros.
Verified logic determines width, precision split and validated append
ranges, reusing proven float slots and output bounds. Raw C visibility and
lifetime, valid typed variadic arguments, effective locale, and floating
machine effects remain trust boundaries. The guard matrix asserts emitted
bytes, return, errno and floating exception flags, including register and
stack arguments, all four rounding modes, and up to 8,192 precision digits.
