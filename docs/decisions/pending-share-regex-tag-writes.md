# Try sharing regex tag writes between the matching engines

**2027-01-02 · Trial, not adopted on x86-64**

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
AArch64 53249923809 saved 332 executable bytes in each layout; all other
allocated-section buckets were unchanged.

Native x86-64 run 53250526237 rejected the alternate-layout tagged row
(+16.39–16.77%, +22.39–23.42 ns) and nested row (+6.26–7.81%,
+12.61–15.27 ns) with one and two threads. All four losses exceeded
both gates and were outside the A/A middle half. Native differential,
shipped corpus replay and x86-64 verification 53249741692 passed.
Do not ship the shared writer on x86-64. Keep any
[AArch64-only variant](pending-share-arm-regex-tag-writes.md) separate.
