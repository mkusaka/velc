# Native binary32 expf and logf

Rust translations of the pinned musl v1.2.6 Arm scalar implementations
and numerical tables, Copyright (c) 2017–2018 Arm Limited, MIT. Preserve
LICENSE-FLOAT32-MIT and UPSTREAM-FLOAT32-SHA256. This uses no external libm dependency
and is not a binary64 exp/log wrapper.

Verus checks the actual executable bit-domain routing and table
selection/index bounds, modular scale/exponent arrangement, and
ordinary vs exceptional paths. Raw MOVD is deliberate: otherwise LLVM
can replace a bit-domain zero decision with a floating compare that
misclassifies DAZ subnormals. Widening, binary64 polynomial operations,
narrowing and x86 exception behavior are trusted hardware/refinement
boundaries; the code does not prove approximation error or a correctly
rounded result for every input.

check.sh and strict.sh perform no-fallback same-object static and actual
owner-checked shared comparison, with 2,432,896 observations per mode
of linkage against pinned musl. Both values and x87/MXCSR flags and
preseeded errno matched for all four rounding modes, with DAZ/FTZ
sampled on and off and masked traps. Verus object equals ordinary rustc.
No full-domain enumeration or unmasked-trap guarantee is claimed.
