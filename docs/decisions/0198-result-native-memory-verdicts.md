# 0198: Expose the shipped memory-entry proofs in the public map

**2027-01-01 · Adopted**

The assembly gate already checks the complete emitted `strlen`, `memcmp`,
`memcpy`, `memmove` and `memset` result and advancing loop measures on both
processors, including the separately indexed/archive and exported/DSO
entries. Record a distinct emitted-byte verdict. It is not a Verus Rust
safety verdict. Do not extend it to neighboring aliases or wrappers for
which the native route has not been checked.

The pinned results are the first NUL index, the first unsigned byte
difference or zero, the original destination with an exact byte copy
(disjoint for memcpy, snapshot for memmove), and the original destination
with exactly the low-byte fill. Native assumptions are V3 and I14/I16 for
`strlen`, I15 for the memory operands, and I17 for x86-64 dispatch where
used. O2/O3/U3 remain visible for the separate source `strlen` proof.
No callback return, language-level provenance or async behavior is inferred.

Recheck the actual entry bytes and measures, including warm/cold dispatch,
Arm DC ZVA and vector-tail routes. The existing wrong branch, stride,
load or store, public export and archive-index controls must still fail
at their exact checks. Run the complete native memstr fixtures and compare
all importer objects to the merged step base. The runtime is not edited.
