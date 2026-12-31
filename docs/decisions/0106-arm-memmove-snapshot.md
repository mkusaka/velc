# 0106: Check the Arm memmove overlap paths against the initial snapshot

**2026-12-31 · Adopted**

**Decision.** Reuse the AArch64 copy decoder, but track the stores before
each load and prove a directional frame invariant at the two additional
cutpoints. The aligned disjoint loop keeps the same frame and cursor
contract. Check the separate indexed and exported `memmove` spans, even
though their bytes are identical to the pinned `memcpy`.

**Trial.** The native interpreter disassembly (work run 52916850905)
matched the existing 1212-byte copy pin. Absolute write/read overlap tests
throughout the directional loops were slow in a local Z3 5.5.0 trial.
With established copy direction, non-overlapping relative bands suffice;
use physical interval checks when there is no direction premise and for
the two early-store counterexamples. The latter use concrete overlap gaps,
so the controls cannot pass on a conservative relative-order violation
alone. A low-address early store on the forward path did not itself
clobber a later read; the wrong version instead writes its high pair early.
The revised local archive/link fixture took about eight seconds.

**Limits.** This is an instruction-subset check of all valid input lengths,
not a search over short strings or sample alignments. It depends on the
handwritten decoder, the stable-input premise, and the normal AArch64
memory/ABI model. There is no x86-64 overlap-path claim. Revisit when the
compiler changes either copy body or the underlying ABI contract changes.
