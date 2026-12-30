# Check value projections of the lock atomic leaves

Use a single thread and a single fresh `AtomicU32` in every fixture.
There is one initial write and no other atomic words or reader. All
operands range over u32 except for the arithmetic preconditions below.
Keep default memory checks and `uninit-checks`, with no explicit unwind
bound. No stubs or replacement atomic implementations are introduced.

| Body | Orders and input restrictions | Projection and wrong version |
|---|---|---|
| `exchange` | Release, AcqRel or SeqCst; Acquire also possible when `from == 0` | Success needs a match and leaves `to`; failure must report a mismatch and preserve the word. Flip bit 0 of `to` |
| `exchange_weak` | Same | Success needs a match and leaves `to`; failure may be spurious and preserves the word. Flip bit 0 of `to` |
| `swap` | Release, AcqRel, SeqCst | Return initial word and leave supplied value; flip bit 0 of the supplied value |
| `add_one` | SeqCst, initial value below u32::MAX | Leave initial value plus 1; add 0 |
| `subtract_one` | Release, AcqRel, SeqCst; initial value above zero | Return initial value and leave one less; subtract 0 |
| `latest` | SeqCst | Return and leave initial value; add 1 |
| `read` | Relaxed, Acquire, SeqCst | Return the only possible value in a one-entry history; flip bit 0 of the result |
| `write` | Release | Leave supplied value; flip bit 0 before the store |

The executable checks do not assert erased histories, permission IDs,
visibility, weak failures on hardware, or interleavings. Loom and the
existing weak-memory work still address those distinct questions. Binding
full Verus clauses and named helpers keeps the scope under review.
Trial 52861996864 passed all eight pairs on both CPUs (46 s AArch64,
24 s x86-64 with four workers). The checks now join the manual owners
sweep. Replay `python3 verification/bounded/trusted/check.py --suite owners`
with the pinned Kani and vstd arguments from `.github/workflows/trusted.yml`.
