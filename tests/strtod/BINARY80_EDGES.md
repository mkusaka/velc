# Binary80 decimal edges against pinned musl

Default decimal text goes through the shared ring of
[record 0173](../../docs/decisions/0173-musl-floating-ring.md). These fixtures
check that shipped route from outside. The separate decimal stages they were
first written for are no longer reached by either policy; their proofs and
wrong versions say nothing about the ring. Their description is in the
history of this directory.

Each script links one C object against static musl, the static core and one PIE
run by both loaders. The records hold the result bits, end or count, errno,
exception flags and the control word, over the precision and rounding modes.

| script | edge | rows that must equal musl | optional `PRIOR_CORE` |
| --- | --- | --- | --- |
| `bounded-pc.sh` | normal numbers, PC24/53 | all | differences are counted; none is required or refused |
| `near-min-dec80.sh` | exponents −16383 and −16382 | all | must differ in some row |
| `full-divisor.sh` | midpoint and independent deeper-subnormal edges | both 10,752-row matrices and eight guarded-stack rows | not used |
| `s64-divisor.sh` | extended division bands | all 4,704 comparison rows and the guarded-stack cases | must differ in some comparison row |
| `s65-floor.sh` | exponents −16447 to −16445 | all | must differ in some row |
| `deeper-min-dec80.sh` | exponents −16387 to −16384 | 1,280 chosen rows, with the errno rule of `underflow_errno.py` | chosen rows differ from raw musl somewhere, before that errno rule; the other rows equal the current core |
| `normal-dec80-overflow.sh` | decimal positions 4933 and 4934 | 1,280 chosen rows | chosen rows differ from musl somewhere; the other rows equal the current core |
| `early-dec80-overflow.sh` | decimal positions above 8222 | 1,536 chosen rows | as for `normal-dec80-overflow.sh` |
| `early-dec80-underflow.sh` | decimal positions below −16573 | 1,280 chosen rows | the result bits of a chosen row differ from the current core; the other rows equal it |

The last four scripts do not require the other rows to equal musl. Three of
them print how many differ; `early-dec80-underflow.sh` prints only how many
rows it left out.

The live decimal wrong versions change the x87 half-tail constant
(`x87-plan-negative.sh`) and the quotient stored by the ring
(`s64-divisor-negative.sh`). The x87 instructions and calling convention
remain trusted. Hexadecimal edges now use a separate reader and stage;
`early-hex80.sh` and `hex-range-traps.sh` check raw native observations.
Neither path claims the retired binary80 integer hex cut.
