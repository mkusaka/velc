# 0185: Prove the array index before native pointer addition

**2027-01-01 · Adopted**

Keep the native `ptr::add` operation. The shared `velc-base::caller::ptr_add`
leaf assumes only O2: a zero byte displacement or an in-bounds displacement
within one allocation gives that address and retains its provenance. A
nonzero displacement fits `isize`; no byte is read or written. The bounds of
an `Extent` model the same actual array already borrowed by the C entry
(I1/I14), not a new caller-provided predicate. Verus proves subrange and join
bounds and checks the actual index passed to the leaf.

This replaces the trusted `Extent::element` adapter with a proof and a
single reusable primitive. The offset-only Verus control passes zero at
the real call, and the native test calls the primitive with an actual
array including its one-past pointer. It no longer uses fabricated
integer addresses. A native wrong version makes the primitive return its
input regardless of the offset.

The pinned Verus does not support `ptr::add` directly (53160924970).
Replacing it with `with_addr` changed the objects on both CPUs
(53161205720, 53161249254). In the shared-leaf trial, the allocation-bounds
specification needed the existing inline ghost convention to prevent an
emitted symbol (53167401780, 53167802390). The next trials identified the
missing split/join obligations (53168168610, 53168172427), then rejected a
misspelled width helper before proof (53168868645, 53168873948). These are
not wrong-version refusals.

The hooked native test initially ran in `core`, which reused the unmodified
import of `velc-base` even for the wrong version (53175499763, 53175468877).
Run the test in the primitive's owning crate instead, so the native wrong
version changes the operation the test executes.

Native verification and object pairs against the repaired step-120 base
passed on x86-64 and AArch64 (53174646062, 53174649974). The real-index
postcondition controls failed on both (53175455080, 53175461951). Assembly
checks passed (53175467954, 53175468877; the latter then failed at the
misrouted test). Replaying in the owning crate passed 5,000 cases and
refused the primitive's native wrong version on each CPU (53176427033,
53176431161). Plain Cargo and global negatives passed (53175491698,
53175495750). The proof map frees ten public names (sixteen target rows).
AArch64 `wcslen` and the three transform names still need `zero_words`;
there is no result or termination promotion.
