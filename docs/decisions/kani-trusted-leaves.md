# Check executable Verus assumptions with Kani

Verus assumes trusted bodies' contracts. Use Kani 0.69.0 and the pinned
vstd to check the executable projections on native Linux AArch64 and
x86-64. Kani is dual-licensed Apache-2.0 or MIT. Check the archive SHA-256
before extraction; neither tool is shipped.

Mount each harness in a private copy of the exact crate as a child module.
This reaches private leaves without changing any reviewed declaration.
Bind the Verus clauses and named spec helpers to the Rust projection.
A wrong version must fail only the named property, not compilation,
unwinding or an unrelated property. Kani checks pointer safety and enables
experimental uninitialized-memory checks. It cannot check erased rights.

## Bounds

- `slice_of`: arbitrary initialized bytes at concrete lengths 0–4, unwind 6.
- `read_byte`: lengths 1–4 through the first zero, symbolic nonzero bytes
  before it and a symbolic index including the zero, unwind 5.
- `record`: 1–4 slots at a symbolic index, final slot null. Each other slot
  selects one of two live arrays `[symbolic byte, 0]`. Kani checks address
  and nullness, not Verus provenance, which is read from the source. Unwind 5.
- `present`: 1–4 slots at a symbolic index, non-null then null; each non-null
  pointer names a distinct live one-character array. Unwind 5.
- `read_pair`: 1–4 pairs at a symbolic index, symbolic nonzero tags then
  zero and arbitrary payloads except uninitialized AT_NULL. Unwind 5.
- `copy`: initialized four-byte target, disjoint arbitrary source of each
  length 0–4, all fitting offsets and every target byte. Unwind 6.
- `Room::array`: initialized `u8` arrays of length 1–4, unwind 6.
  `Room::over` checks just the length from 0–4, with no loop.
- `Text::first`: lengths 1–4 through zero, every suffix and prefix length
  not including that zero, unwind 6. `cells_of`: initialized bytes at
  lengths 0–4, checks the non-null address and values, unwind 6.

## Alternatives and evidence

Function contracts help when a verified stub replaces a slow callee. Here
we want to execute each leaf; input fixture sizes dominate the unwind bounds.
Revisit loop contracts if longer loops make that check expensive.

Run 52848763493 at `5b9d2795` passed five harnesses and rejected five wrong
bodies at their named postconditions (96 s AArch64, 64 s x86-64). Kani turns
ordinary Rust assertion messages into placeholders, so use `kani::assert`.

Kani rejected the foreign `strlen` of `CStr::from_ptr` in run 52849752986.
A Rust callee model in run 52851157464 still reached an unsupported
unsized `CStr` initialization check. Keep the checks on and test
`Text::slice` natively for every 1–4-byte string and every suffix. It must
reject a truncated result; this gives no Kani or memory-safety credit.

Run 52851893322 at `d86c1ecb` passed ten Kani checks plus the native test,
all body controls and the extra uninitialized AT_NULL load control (180 s
AArch64, 100 s x86-64, four workers). Run 52851959022 passed the separate
object-verification jobs; these changes do not edit shipped sources.
