# Prove the SSE2 string mask's borrowed input

**2027-01-01 · Trial**

The string scanner now proves the aligned load address and supplies the
byte permissions and values for the visible lanes. I16 and V5 describe the
one SSE2 load and the key/zero mask. There is no proposition about the
value of any other lane. AArch64 keeps its existing quiet-mask boundary.

Keep one SSE2 instruction template. The checked string leaf uses its
actual byte loans; the legacy byte-range adapter continues to use the
same template through its existing abstract memory contract. Neither
path manufactures a loan for the other. The x86-64 trial verified the
core and matched all three core profile objects (53202736800).

The existing scalar Kani projection still replaces the legacy `key_mask`
call; its source gate now pins both that wrapper and the exact shared
instruction template. The Verus control shifts the actual load operand
out of alignment. The native control changes the shared mask operation.

On x86-64 the whole-product comparison with `c9110769` matched all 222
paths per profile (default, SSE2, AVX2 and direct), and assembly passed.
The proof control failed at the load precondition. The zero/key contract
accepted 11,081 of 20,000 generated cases and rejected the wrong OR-to-AND
operation. The legacy aligned-key check passed 20,000 cases. Both public
string differential suites matched musl in default, SSE2 and AVX2 builds
(53204677111). The legacy Kani probe suite and its two independent wrong
versions passed on both CPUs (53204689517); changing only the shared
instruction template also fails the assembly source pin. Cargo and
global negatives passed (53204680693, 53204685063).

The step-126 base (`a78aff6d`) already uses V3 for emitted memory proofs
and V4 for the wide zero mask. This group therefore uses V5. Its native
comparisons must be repeated against that base. Both the clean base and
this candidate currently stop `--contracts-only` at `velc-base/errno::store`.
The clean base also refuses the native-table receipts for `search::kept`,
`temp::writable`, `temp::attempt`, and `wait::store_at`. This group does
not change those contracts or fixtures.

The trial's step-124 proof map changed nine x86-64 safety rows only: `strlen`, `strnlen`,
`strchr`, `strchrnul`, `index`, `strrchr`, `rindex`, `strcspn` and `strpbrk`.
