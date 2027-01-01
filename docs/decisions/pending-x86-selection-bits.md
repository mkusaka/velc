# Check the x86-64 selection bit transport

**2027-01-01 · Trial**

Prove that `bits32` and `bits64` pass the exact IEEE encoding to the
selection kernel. The existing H1 transport contract covers both Rust
`to_bits` and the original register-only `MOVD`/`MOVQ` on x86-64. A const
selector preserves the moves used in selection and retains `to_bits`
for the other callers. There is no new floating-point arithmetic or
exception-state model. This step does not change any C entry verdict.

Direct forwarding to the existing `to_bits` wrapper passed a small move
probe (53154082235) but changed integrated x86-64 instruction scheduling
(53155622212). The const-selected transport kept all x86-64 core variants
and `velc_math.o` byte-identical in the integrated trial (53156605916).
The wrong versions flip one bit after the actual transport call. The
standalone selection control also mounts the shared transport source and
still changes the live first-NaN route. Native behavior is checked by
`tests/math-selection/parity.sh` on x86-64 and the Arm math suite for the
unchanged Arm paths of the shared transport.
