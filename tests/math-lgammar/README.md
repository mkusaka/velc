# Reentrant binary64 and binary32 log-gamma
Native pinned Sun/FreeBSD musl v1.2.6 operation order. Uses owned logarithm,
floor and narrow-range trig kernels, not host libm. Real reflected quadrant
dispatch has a checked total branch/table bound; the table choice and
full binary64/binary32 approximation, status and ABI are not machine-proved.
Regenerate the assembly with
`python3 crates/velc-lgammar/regenerate.py MUSL_SRC CONFIGURED_BUILD`.
Archive bodies are strong hidden; the public weak names are co-addressed,
and in the actual interpreter the bodies are local and not in dynsym.
No non-reentrant APIs or signgam state are added.

720,000 raw result/errno/sign-pointee/CW/SW/MXCSR records each for the
same C object with static linking and the same unchanged PIE across both
interpreters. All rounding modes, three x87 precision settings, differing
SSE RC and seeded flags, FTZ/DAZ, NaN payloads and signed zero sampled.
Floating traps are masked.
Unmodified stock lgamma_r exits silently. Unmodified stock lgammaf_r exits 0
with one identical numerical diagnostic across all four routes:
at -0x1.0c34b4p+3 the returned sign is -1 and its value is ~1.62 ULP from
the fixture's ideal. This is an admitted pinned diagnostic, not a clean
stock pass.

Independent mpmath 1.3.0 (180 decimal digits, sampled finite nonpole input
0.000244140625 <= |x| <= 1048576) finds no sign differences among 1,182
cases. Maximum encoding distances by RC 0/1/2/3 are 6/21/18/20 for binary64
and 15/20/21/39 for binary32. These are diagnostic samples, not a global
error guarantee or correctness-of-rounding theorem.
