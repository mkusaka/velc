# Whole qsort and qsort_r comparison budget (Linux x86-64)

The actual entry chooses a zero-work path, small insertion, or optional
adaptive prepasses followed by heap construction and extraction when
needed. The small route proves its exact triangular upper bound
n(n−1)/2 for n<=12. The monotonic scan and the middle sample charge only
executed comparisons, including failed ones. The limited insertion trace
counts each actual adjacent comparison; it charges at most one
non-swapping comparison for each insertion, including a failed repair.
A full adaptive attempt including scan, sample, and repair has at most
3(n−1) callbacks once eligible. Heap construction has its separately
proved bound of 2(n−1); each of the n−1 extraction iterations has its
existing maximum of 126 for this address width. Thus for positive n all
actual routes are bounded by 131(n−1). The empty and zero-width
branches spend no callbacks. These are ceilings, not expected counts.

The same C object runs under the two static providers and under the two
interpreters with one PIE. The native budget is checked against observed
callbacks, including descending arrays that attain the small triangular
ceiling. Pinned musl must pass the same independent order, record and
pointer checks, but its callback counts are not required to equal velc's.
A real repeated terminal insertion callback fails the proof. On the
frozen compiler and default flags, the new ordinary and verified objects
are byte-identical to the previous core. Caller-provided ranks,
comparator stability/effects and physical record storage remain trusted.
No whole-library or callback wall-time bound is claimed.
