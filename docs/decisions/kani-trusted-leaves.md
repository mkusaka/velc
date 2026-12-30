# Check executable Verus assumptions with Kani

## Context

Verus assumes the contracts of trusted bodies. A second tool should execute
those bodies on concrete memory and check each observable postcondition.

## Trial and choice

Use the repository's Kani 0.69.0 and pinned vstd, on native Linux AArch64
and x86-64. Kani is dual-licensed under Apache-2.0 or MIT; neither tool is
shipped. Check the release SHA-256 for each architecture.

Compile a private copy of the exact crate sources with the harness mounted as
a child module. This reaches private leaves without reaching into shipped
objects or changing a reviewed declaration. Compare the full Verus requires
and ensures with the text used for each executable projection, and reject
changed postconditions and deliberately wrong implementations independently.
Ghost permission creation itself is not checked by Kani.

The first five checks use these domains, with a symbolic read index:

- `slice_of`: arbitrary initialized bytes at each concrete length 0–4.
  Unwind limit 6.
- `read_byte`: lengths 1–4 through the first zero; all preceding bytes
  are symbolic and nonzero. Unwind limit 5.
- `record`: 1–4 slots including a final null. Every preceding pointer
  selects one of two live backing arrays `[symbolic byte, 0]`. Kani checks
  address equality and nullness, not the provenance in the Verus pointer
  equality. The load's provenance is read from the source. Unwind limit 5.
- `present`: 1–4 slots, non-null then null, each non-null pointer into a
  distinct live one-character array. Unwind limit 5.
- `read_pair`: 1–4 pairs, symbolic nonzero tags then zero, arbitrary
  payload words except an uninitialized AT_NULL payload. Unwind limit 5.

Kani checks pointer safety and enables experimental uninitialized-memory
checks. A wrong version must fail only the named property or, for the
AT_NULL load control, only the expected uninitialized reads. The clause
comparison binds the named spec helpers as well as the function clauses.

## What would change the choice

Function contracts are useful when a verified stub replaces a slow call;
these leaves do not need one, and stubbing the target would not check it.
Loop contracts can remove an unwind bound, not make a four-element test
cover unallocated objects. Revisit them for leaves whose loops dominate.

## Evidence

Run 52848763493 at commit `5b9d2795` passed five harnesses and rejected five
wrong bodies at their named postconditions on both targets. The four-worker
check took 96 seconds on AArch64 and 64 seconds on x86-64. Fetch and setup
added 15 seconds per target. The clause check rejected five changed ensures.

The initial run showed that standard Rust assertion messages become a generic
placeholder in Kani. Use `kani::assert` so an unrelated failure cannot satisfy
a control. No shipped source changed.

Run 52849752986 found that Kani does not implement the foreign `strlen`
called by `CStr::from_ptr`. Run 52851157464 tried a Rust model of that callee,
but Kani's initialization checker does not support unsized `CStr` even then.
Keep memory checks on and test the shipped `Text::slice` natively instead:
every 1–4-byte string through its first zero, and every start within it.
The same projected postcondition must reject a truncated result. This test
uses native `strlen` and does not give Kani or memory-safety credit.
