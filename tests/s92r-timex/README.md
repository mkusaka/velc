This is a newly reconstructed Linux x86-64 LP64 candidate, not recovered d280
source. The two public functions share an executable route projection and the
existing Linux native raw errno conversion. Pointer lifetime, C/assembly ABI,
kernel writes and adjustments, and actual errno storage are outside the proof.

The native fixture uses only zero-initialized modes=0 inputs, including the
monotonic denial, each with its own record. It never tries to adjust the clock
or prints time data. The same C object is planned for static and same-PIE
comparison against pinned musl. Native fixtures and Verus require requalification.

The new header is provisional. Its timex layout and listed constants are based
on the native x86-64 Linux layout, not a comparison to the missing pinned musl
header. In particular the reference's additional macros/layouts (including
ntptimeval, if present) must be checked before this header may qualify.
