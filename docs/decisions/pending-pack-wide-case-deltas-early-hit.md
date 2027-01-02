# Share wide case deltas without changing the interval search

**2027-01-02 · Adopted for handoff**

Keep the two-bound search and return on the first containing interval.
The [lower-bound-only trial](pending-pack-wide-case-deltas.md) lowered
size but delayed a UTF-8 class match. Store a u16 mask and two byte
indices per property; the case-delta palette occupies 1,024 bytes, and
properties are decoded after a hit. The pinned generator checks the
reconstruction of all original oracle rows. The packed certificate checks
coverage, ordering, valid deltas and the original whitespace projection.

In native LAND 127 runs `53235434395` and `53236020966`, the regex links
lost 992 bytes each layout on x86-64 and 1,004 bytes on AArch64. The UTF-8
class match's paired medians were 1.004×/0.981× (x86) and 1.004×/0.993×
(Arm). The latest Arm case-sensitive SDK comparison also saved 1,004
bytes per layout: 1,024 fewer read-only bytes for 20 more executable
bytes, with unwind, initialized writable and BSS sizes unchanged. The
refreshed native timing gates passed on both CPUs and layouts
(`53238370779` and `53238372287`).

The native generator, full Unicode static and same-PIE comparison, and
object/ABI gates passed on the refreshed base (`53237071197` and
`53237071622`). Local Arm Verus proves 125 items at default budgets and
matches rustc's object; x86 Verus and rustc also agree (`53237124102`).
The stale mutant inventory and malformed selector attempts were fixed
before the native proof controls (`53238369728`, `53238369448`). The
live swapped-delta version changed the native checksum; its changed
decoder also violates the row contract.
The verdict labels do not change; the 18 affected termination descriptions
now name `locate`, which contains the same checked search loop.
