# Native binary80 tangent, Linux x86-64

Uses the checked binary80 medium/large reduction and validates live
quotient parity selecting tangent or compensated cotangent. The x87
kernel evaluates both pinned binary80 polynomials, near-π/4 complement,
and split compensated reciprocal. No FPTAN, downcast or foreign runtime.

The pinned internal kernel comparison covered 720,000 raw rows. The
native release gate compares 540,000 identical ABI values, CW/status,
MXCSR and errno records in each static/same-PIE execution. It includes
actual complement cutoff, near-π/2 input neighborhoods, large finite,
IEEE exceptional values, x87 modes and precision controls along with
DAZ/FTZ/sticky combinations. Original libc-test tanl.c is silent in all
four. Changing the actual selector to the next quotient bit makes the
proof fail before emitting an object. Independent mpmath at 5,150
decimal digits: 522 of 611 exact, maximum difference one encoding
step. This is not uniform accuracy, a proof of hardware arithmetic,
or equivalence on unmasked traps and unsupported extended encodings.
