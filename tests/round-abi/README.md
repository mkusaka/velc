# Native entry identity and rounding cells
On Linux x86-64 long and long long have equal widths, but the pinned musl ELF
provides distinct entries for lrint/llrint, lround/llround, and the float
variants. The separate sections preserve those identities without adding a
data-dependent branch to the native conversion. The same address distinction
is restored between index and strchr, and memalign and aligned_alloc; all
earlier semantics and pointer ownership contracts remain in force.

In a finite input binade with an encoded fractional suffix, the live
round_bits32/64 helpers now prove the selected adjacent suffix cell has
absolute signed displacement strictly less than its width, is exact iff
the dropped suffix is zero, and is on the directed side in up/down modes.
Nearest/even and ties-away choose a minimum-distance cell over all integral
candidate offsets, with even retained prefix at a nearest/even tie.
This is a result about the actual retained encoding prefix and dropped binary
suffix. It does not introduce a model of SSE exceptions or prove the entire
C float-to-integer ABI. The long and long-long round-to-nearest entrypoints
still use native cvt/cvtt for the hardware stage. A false nearest-cell
contract comparing competitors to the wrong input is rejected.

One C object observes all twelve distinct native addresses on pinned and
owned static runtimes and one PIE under both, validates byte-search offsets
and allocation alignment, and checks 5,632 finite eighth-unit cases against
an independent integer oracle across four rounding directions, including
halfway cases of either sign. Flags and errno agree with pinned musl on this
matrix; the existing 507,648 raw value/status cases remain separate.
