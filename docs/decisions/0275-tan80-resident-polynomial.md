# 0275: Keep the binary80 tangent polynomial temporaries on the x87 stack

**2027-01-02 · Adopted**

The residual x86-64 tangent row still spilled the square, the second
polynomial and the cubic factor, then reloaded all three for the final
combination. Keep the rounded square, fourth power and accumulators in
x87 registers until the common result is ready. The polynomial chains,
rounding precision, tangent/cotangent selection and final result stores
remain; no lower-precision or transcendental instruction is introduced.

Trial 53254563671 reduced the exact survey row from 143/141 to 120/122
ns against musl 89/88. Unreduced tangent improved about 18 ns and the
large and refinement paths about 23–27 ns. Linked text fell 32 bytes in
both links. This is a further reduction, not full parity. The raw ABI
comparison still matched 540,000 rows in each of four static and PIE runs. A wrong
register selection for the last square multiplication must change the
returned bits. The same binary80 instruction and hardware assumptions
apply; this does not claim unmasked trap or unsupported-encoding parity.
