# Signed FILD gradual-subnormal divisor limit

The default masked x87 PC24/53 stage now admits e = −16412…−16384
within adjusted decimal positions −4940…−4931, with a normalized
nonzero coefficient, nonzero residual class, 1–320 retained digits,
no capped sticky bit and at most 4096 units. For this range the
pinned effective precision is 34…62, chop is 2…30 and the real signed
FILD divisor is 2^chop. The next positive power of two, 2^31, does
not fit in i32 and is deliberately excluded. The neighboring
zero/one-bit path, unmasked and PC64 routes and explicit IEEE build
are not changed.

The live verifier checks the widened threshold, power of two,
signed bias and residual image, and native scale. No new assembly,
hardware model or control-word write is added. The native split
operates on the actual PC-rounded signed radix image. The existing
FPREM, subtract, fractional-tail addition, bias removal and scalbnl
produce the real bits and flags; the hardware, C pointer provenance
and entire workspace numerical refinement remain trust boundaries.
Pinned behavior can yield signed zero even for a positive input;
this is not a claim of exact-IEEE semantics.

The compact fixed midpoint and independently bounded edge fixtures
cover every newly admitted exponent. Both gates use identical C
objects for pinned and candidate static binaries and one PIE run
through both loaders. They check output images, both sticky flag
banks, public fenv, controls, consumption and errno; an optional
prior core locks excluded results. The guarded fixture covers e =
−16412 and −16388 with independent read-only input pages and a
protected 16 KiB stack. The former admission and divisor controls targeted
retired stages; `s64-divisor-negative.sh` now checks a wrong quotient stored
by the shipped ring.
