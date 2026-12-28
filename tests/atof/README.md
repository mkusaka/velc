Native atof reuses the actual binary64 conversion path and compatibility
policy used by strtod, supplying a null output pointer instead of mutating
any caller end-pointer. The same lexical, small-integer, and rounding proofs
therefore cover this wrapper's shared parser logic. Raw C NUL-terminated
readability, errno and the CPU floating environment remain the existing
trust boundaries; no new full floating-point proof is claimed.

The matrix compares 12,480 guarded observations of result bits, errno and
fenv (C/C.UTF-8 and all four rounding modes), asserting same-library
atof == strtod(NULL) as well as paired reference parity on the same original
C object. Range effects beyond portable C guarantees are observations of
pinned musl, not portable behavior. For an inexact decimal number that musl rounds up
to a subnormal power of two without a word (M107) the matrix expects ERANGE. The project-only C/C++ SDK declares
atof independently of feature macros; the native archive and owned loader
export the pinned ELF type and binding.

The separate busybox-atof target rebuilds the unmodified pinned BusyBox
single sort applet with FEATURE_SORT_BIG, verifies original sort.o has an
undefined atof and the native pair links solely against selected CRT/libc.
Three fixtures exercise numeric decimals/exponents, reverse order and
numeric field keys. This is an additional workload, not a change to the
stock 115-applet profile.
