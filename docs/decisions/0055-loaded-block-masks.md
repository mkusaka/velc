# 0055: Cross-check two loaded-block masks against scalar predicates

**2026-12-31 · Adopted**

Alive2 treats inline assembly as opaque. The separate mask trial checks
hand-lifted integer instruction graphs for the two 16-byte operations that
feed memory key search and the string comparison stop test. Source hashes
bind the lift to the checked-in ARM and SSE2 instruction sequences; the trial
checks the Z3 binary hash from pinned Verus before invoking it.

Once a block is loaded, memory search must mark exactly the bytes equal to
the key. String comparison must mark exactly the positions where the left
byte is zero or differs from the right. The ARM lift models comparison,
unsigned minimum and `shrn` packing. The SSE2 lift models comparison, AND and
`pmovmskb` packing. After decoding the respective mask layouts, QF_BV queries
ask for any difference from the scalar predicates on all 16 byte positions
and all possible byte values (and all 256 keys). The queries are unsatisfiable;
this is not a bounded random or input-value sample.

Record [0045](0045-x86-comparison-masks.md) is a neighbour: both share x86
comparison-mask operations and hand modeling. It checks `raw::odd16` and
`raw::ymm_same64` of the memory comparison through Kani and against native
instructions, not the key-search and string-stop leaves here. No Kani or native
evidence of that record carries over to these.

Dropping the ARM string difference test and replacing the SSE2 memory key by
zero each made a difference satisfiable. Run 52861704577 took 0.103 s for the
four queries on AArch64, excluding the existing Verus setup. The same tests
passed with the pinned macOS ARM Z3 binary. The wrong versions are only models.

Keep as an on-demand companion to Alive2 and the native comparison tests:
`python3 verification/mask-refinement.py --z3 VERUS_DIR/z3`. The hand lift,
register layout and successful loads are premises. This checks decoded mask
values, not instruction decoding or register allocation, page overreads, pointer
validity, CPU dispatch, loop progress, copying, or complete memory/string entry
points. Do not generalize the result to portable equality of those full paths.
That would need an instruction semantics tool or additional end-to-end proofs
of memory/frame behavior and dispatch.

Evidence: run 52861704577 at
`6c7ec8baf07b5a490c0fb19746c4baed087d4be68b9972c05e99eeb2e78299b0`.
