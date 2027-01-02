# 0271: Keep the scanf refill continuation inline

**2027-01-02 · Trial not adopted**

Keep the already-buffered byte read inline but move the refill and the
following byte read into one cold body. The `Reader` invariant made the
cold branch an exact exhaustion check; the call kept the old refill
contract, input-window loan and error handling. No new trust was needed.

On native x86-64 LAND 128, baseline 53241748513 and trial 53244720093,
`fscanf` grew 656/661 file-backed bytes (624/629 executable and 32 unwind)
in the default/alternate layouts. The `sscanf`, `strtod`, `strtold` and
`wcstod` section sizes were unchanged. The selected static witnesses ran
with both providers in both layouts. The measured size growth is enough
to refuse; no speed or AArch64 qualification is claimed.

The x86-64 scan verification run passed (53244724496). A source-only
before/after comparison with the same entry inventory found all 3,314
proof-map rows identical, including assumptions. Keep the old body and
its mutant. Revisit only with a smaller linked FILE caller, not just a
shared source block.
