# Linux x86-64 rand48 compatibility
Deterministic, not cryptographic. These nine native exports have no host-libc
provider. The cold words are zero, the default multiplier is 0x5deece66d,
and the increment is 11. seed48/srand48 replace only the working words,
retaining any lcong48 multiplier/increment as in pinned musl. No hosted
exports added, no public names for musl's private backing state.
The exponent and significand encoding is proved on the executable path.
SSE2 subtraction of 1.0 from [1,2) is exact (Sterbenz); hardware behavior
and signed zero under downward rounding are checked, not proved. Callers
must serialize global and previous-buffer access and provide aligned
initialized storage of the specified extent. The static previous-seed
address is reused. No atomicity/thread-safety or whole-runtime proof.
