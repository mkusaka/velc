# Check the trusted copy and fill wrappers

Kani runs the shipped Rust wrappers, with memory and initialization
checks on, against digest-bound effects of the assembly callees in a
staged copy. These effects model a complete copy or fill, not individual
instructions. All arrays are initialized. Check an arbitrary byte across
both complete objects against independent pre-call snapshots as well as
checking that the Span addresses and length are unchanged. This is not
an exercise of uninitialized padding or proof of Verus provenance.

| Body | Exact symbolic domain | Wrong versions |
|---|---|---|
| `fill::pair` | 132-byte object, destination shift 0–2, each power-of-two width 1–64 and each `w <= k <= 2*w`; span length `k..k+2`, every fitting offset and fill byte | Flip a fill bit |
| `fill_rep` | 136-byte object, shift 0–2, length 129–132 and any byte | Shorten by one |
| `transfer::pair` | Two 132-byte objects; same object or separate, both shifts 0–2, same window bounds as the fill | Clobber a source byte first |
| `fixed` | Two 132-byte objects; same or separate, shifts 0–2, 130-byte span, offsets 0–2, fixed 128-byte copy; modeled ISA 0–2 on x86-64, 0 on AArch64 | Clobber a source byte first |
| `disjoint_rep` | Two disjoint 136-byte objects; shifts 0–2, length 129–132 | Shorten the copy or clobber a source byte first |

All set unwind 137 for the bounded byte primitives. The native replay
checks original instructions and staged models against pre-call snapshots.
It covers every endpoint length and width above at alignment shifts
0–15 (all paired shifts for copy, shared or disjoint), the same shifts
for fixed copy, and bulk lengths 129, 132, 193, 255, 256, 257, 2048 and
4096 with disjoint complementary shifts. Fill uses bytes 0, 1, 128 and
255 natively. The fixed-copy ISA tests skip levels unavailable in hardware.
A shortened native model must fail each exercised test. The existing
`core/line_fill` property test, not this sweep, reaches the large ARM
cache-line zero path. No machine registers or hardware behavior outside
these directed cases are credited.

Dispatch `mem-store` or replay `python3
verification/bounded/trusted/check.py --suite mem-store` with pinned
Kani/vstd. The ordinary core push gate stays unchanged.
