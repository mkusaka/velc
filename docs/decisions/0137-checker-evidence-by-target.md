# 0137: Keep decomposition evidence at the calls and targets that use it

**2027-01-01 · Adopted**

The macro-operand scan in `verification/proof_map.py` keeps qualification and
method syntax. A binary128 operand names its quad helper, not the C entry
whose symbol happens to be the last word. Unresolved paths keep local
candidates without guessing a bare C symbol. The controls check the edges to
`Q::copysign`, `exponential::exp10` and `basic::modf`, and check every Arm quad
row for the spurious H1, I33 and U3. The real scalar `exp10` path still uses
`modf`. All 84 quad rows marked by the review lose those false premises; 83
change in this merge because the earlier scope repair already fixed `nanl`.
There is no safety, result or termination category change in these repairs.

The I33 and U3 sites of `frexp` and `frexpf` are x86-64 only. Both widths of
`modf` still take the erased right on both targets. Arm `frexp` still needs
writable output storage on finite input under its C contract. The proof-map
self-test checks both widths, both targets and both names of the premise.

The merge keeps the active-mount rule from the preceding checker repair.
`mutants.py --test` exercises the reviewer's test-only mount and requires the
changed dependency's imports even if the caller would emit the expected
rejection. The suite also rejects a resource-limit diagnostic as proof of
refusal. The original checker accepted the optional Z3 `WARNING: ` prefix
on proof and ownership errors; [0141](0141-completed-refusals-and-indirect-scope.md)
supersedes the ownership part. The mutation survey's dependent-crate diagnostic
extractor uses the same prefix convention; other proof classifiers in
`verification/` use JSON or already match the diagnostic without an anchor.

The H2 evidence now names the math-edge and decomposition checks, not the
logarithm-base suite. Record 0132 gives the float-slice SHA actually named by
both sets of core-pair runs. The proof-map test pins the two evidence sources
in the assumption and contract index and checks the record's baseline.
The derived PBT table was refreshed. The integrator regenerates the public
proof map and the other derived inventories from the combined tree.
