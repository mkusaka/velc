# Try sharing regex tag writes between the matching engines

**2027-01-02 · Trial in progress**

Keep the parallel matcher's inline empty-tag check, but use the shared
out-of-line writer for nonempty ranges. The backtracker lends its
exclusive rows as slices of cells with the safe `Cell` conversion. The
writer keeps the same order, bounds checks and offsets; no new unsafe
operation or trust premise is needed.

Check tagged matches and back references, not only match existence.
Measure both layouts: a call on tagged parallel matches may pay for
sharing even when rare in a particular input. Keep the existing empty
range fast path and reject a reproducible cost beyond the speed gate.

Native x86-64 LAND 128 baseline 53241748513 and trial 53249736246:
448 executable bytes saved in each layout, with read-only, writable, BSS
and unwind sizes unchanged. Both provider witnesses ran. Source-only
attribution kept all 3,314 proof-map rows identical, including assumptions.
