# 0311: Check the shipped zeroing wrappers

**2027-01-03 · Adopted**

Musl 1.2.6's `bzero` and `explicit_bzero` send the original destination and
count to `memset` with a zero fill. The `explicit_bzero` barrier comes after
the call. Scout 53342583168 located the tail branch and the retained call
in the actual artifacts on both CPUs. Check their operands and binding to
the owned, previously checked `memset`; check the frame and return of the
explicit call. No change to execution or interposition is needed.

I15 and V3 cover the exact writable span, including an empty span requiring
no stores. V15 covers the wrapper instructions, native call frame and
relocated target. The result is zeroing of that span and termination, not
Rust raw-pointer safety, erasure of other copies, or a prediction about
caller-side optimization or other compilers.

Refuse wrong fill, count, saved frame, relocation, linked target and
archive/dynamic owner. Replay zero lengths, uninitialized output, and
write guards with pinned musl in static executables and under both loaders
using the same PIE. Compare every object on both targets.

Adopted with run 53344206199: full Verus, the emitted checks with every refusal
above, and 38 guarded cases on each CPU; objects identical.
