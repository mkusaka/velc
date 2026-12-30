# Native binary64 atan and atan2

SunPro / SunSoft-derived musl v1.2.6 implementation, independently translated
to native Rust with both complete notices and reference SHA-256s. No calls to
another libm. Linux x86-64 uses selected explicit SSE instructions rather than
letting constant folding erase large-argument inexact and tiny underflow.

The checked executable routing selects sign quadrant, four polynomial
reduction intervals, exceptional domains, and exponent-gap shortcuts.
It does not prove polynomial approximation error, globally correct rounding,
or CPU/FP environment behavior. Same-object tests compare raw return bits,
errno seeded to an unchanged sentinel, and both MXCSR and x87 sticky flags
across the four standard directed modes, signed zeros, NaNs, infinities,
subnormals, reduction thresholds, and independent random bit patterns.

Native static and real owned-interpreter comparison use 84,528 records
and check both dynamic function owners against the provider inode. A
separate exact comparator includes the pinned upstream vector headers,
giving 7,242 rows. The original libc-test mathematical oracle drivers
unmodified pass musl but cannot link velc due to missing long-double
classification, copy-sign and scaling helpers (plus scalbn); they are not
promoted as candidate passes. Pinned hashes and fixture files are included
in this isolated workspace. No controlled throughput comparison run.
