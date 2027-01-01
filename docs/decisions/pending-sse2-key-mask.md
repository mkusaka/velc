# Prove the SSE2 string mask's borrowed input

**2027-01-01 · Adopted**

The string scanner now proves the aligned load address and supplies the
byte permissions and values for the visible lanes. I16 and V6 describe the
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

The initial step-126 base (`a78aff6d`) used V3 for emitted memory proofs
and V4 for the wide zero mask. The current base (`6263c8bb`) uses V4 for
string padding and V5 for the wide mask, so this group now uses V6. The
full product matched the initial step-126 base: 112 Arm unit objects and 13 packaged paths
(53208845107), and 222 paths in each of the four x86-64 profiles
(53208848968). Focused contracts and wrong versions passed on the
applicable targets, independent assembly passed on both CPUs
(53209399129, 53209402798), and Cargo passed (53208852630).

The x86-64 core proved and matched the rustc object, but the later coverage
gate refused the already integrated Arm-only `zero_marks` anchor in the
common `wcslen` row (53208848968). The separate metadata-only repair
(`b3f8e96d`) resolves it. At that stage both the clean base and the
candidate failed `--contracts-only` at `velc-base/errno::store`: the
source had `opens_invariants none`, missing from the stored model.
The clean base also refuses the native-table receipts for `search::kept`,
`temp::writable`, `temp::attempt`, and `wait::store_at`. This group does
not change those contracts or fixtures.

On step 124 and the initial step-126 base, the proof map changes nine
x86-64 safety rows: `strlen`, `strnlen`, `strchr`, `strchrnul`, `index`,
`strrchr`, `rindex`, `strcspn` and `strpbrk`. The current base's checked
copy and padding paths also leave only the source mask for `strcpy`,
`stpcpy`, `strxfrm`, `strxfrm_l` and `__strxfrm_l`: fourteen names and
fourteen target safety rows in total (fourteen names over thirteen
executable lines in the step-126 blocker). No result or termination
category changes. Against `6263c8bb`, both native whole-product comparisons and
assembly checks passed (53210770285, 53210775654). The Arm contract
check passed; the x86-64 run also passed core verification and
Verus/rustc parity, the proof refusal, and the native contracts and
wrong versions. These did not clear the separate source gates on that base. The
[errno-frame evidence repair](pending-errno-frame-evidence.md) handles
those gates on `cbf570b9` without renewing native receipts. The exact
base comparison on both CPUs (53214295878) passed for every product
path and all four x86-64 profiles. Assembly, Verus/rustc parity, focused
native checks and their wrong versions, the shifted SSE2 proof operand
control, plain Cargo and global negatives all passed. The live map on
this base still changes exactly fourteen x86-64 safety rows.

## Next safety groups

On `cbf570b9`, the one-body ranking after the key mask leaves
`sleeping::pause` (three names, three x86-64 rows) and `sem::live` (two
names, four rows) as the only groups with more than one name. Defer both.

- `sleeping::pause` itself needs an effect-free instruction model, not a
  C loan. Its remaining exported closure reaches the reserved allocator.
  A checked C handoff would have to recover the original live allocation
  and exclusive deallocation right for the exact non-null base pointer
  (or take the null no-op), and tie the heap's shared lock to its live
  publication and the right granted by the actual acquire. A copied or
  freed pointer cannot produce a fresh right.
- `sem::live` would need an initialized, aligned, live `Sem` loan and a
  borrow of the same `Shared` invariant published by successful creation,
  tied to the two atomic word identities and matching futex mode. The
  lifetime must exclude destroy or reinitialization while borrowed; for
  process-shared or named storage it must also establish that all mappings
  use the same underlying words and publication. The pointer alone does
  not create any of these rights.

The remaining shared-body candidates each gain at most one name. The
next wide entry candidate is `wcsnlen` (one name, two rows); its bounded
loan must still allow a null pointer when the bound is zero.
