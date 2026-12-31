# 0043: Check executable Verus assumptions with Kani

**2026-12-31 · Adopted**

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

| Function | Domain | Unwind | Credited | Not credited |
|---|---|---:|---|---|
| `slice_of` | Concrete lengths 0–4, symbolic initialized bytes, no read index | 6 | Slice length and bytes | Ghost input rights |
| `read_byte` | Lengths 1–4 including the final zero; all earlier bytes symbolic and nonzero; symbolic index including zero | 5 | Byte at the index | Ghost input rights |
| `record` | Lengths 1–4 including the final null; every other slot points to one of two live arrays `[symbolic byte, 0]`; symbolic index | 5 | Address and nullness | Verus provenance, read from the source |
| `present` | Lengths 1–4 including the final null; the non-null pointers point to distinct elements of the same `[c_char; N]` backing array; symbolic index | 5 | Presence bit at the index | Ghost input rights |
| `read_pair` | Lengths 1–4 pairs; symbolic nonzero tags then zero, arbitrary payloads except an uninitialized AT_NULL payload; symbolic index | 5 | Tag and nonzero-tag payload; no uninitialized load | Ghost input rights |
| `copy` | Initialized symbolic four-byte destination, disjoint symbolic source of concrete lengths 0–4, every fitting offset and every destination byte | 6 | Values and frame | Uninitialized destinations and ghost rights |
| `Room::array` | Concrete lengths 1–4 of initialized symbolic `u8`s | 6 | Returned elements | Ghost input rights |
| `Room::over` | Every length 0–4 of a slice of initialized symbolic `u8`s | No explicit bound | Length only | Ghost rights for the borrow |
| `cells_of` | Concrete lengths 0–4 of initialized symbolic `u8`s | 6 | Non-null pointer and reconstructed bytes | Creation of permissions |
| `Text::first` | Every suffix of a 1–4-byte string ending at its first zero, and every prefix of that suffix not including the zero | 6 | Returned prefix | Ghost input rights |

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
