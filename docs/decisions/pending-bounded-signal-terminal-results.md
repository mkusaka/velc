# Check native signal-set and descriptor results

**2027-01-02 · Result checks**

The signal-set entries execute in both native builds. Musl 1.2.6 uses a
single 64-bit word of `sigset_t` on these targets, with `_NSIG == 65`.
The oracle checks the result, errno, low word and arbitrary frame word.
A shared aligned arena represents exact aliases, overlapping tails and
disjoint sets. Disjoint placements can be compacted without changing any
word used by musl. Also supply unwritten storage to operations that only
write it, and an arbitrary pointer on branches that do not access it.

Private signals 32 through 34 are excluded from fill and mutation but not
membership. The controls include filling those bits, denying their
membership, and clobbering a tail word. The only stub is the per-thread
errno slot. These calls do not touch the kernel or any library atomic.
