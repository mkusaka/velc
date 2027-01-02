# 0288: Native setvbuf buffer setup

**2027-01-02 · Trial not adopted**

Compare Linux LP64 setvbuf with musl 1.2.6 `src/stdio/setvbuf.c`.
Use the shipped entry, arbitrary valid buffer extents, all mode words and
all live FILE backends. Observe one arbitrary caller byte and buffer word
with independent FILE metadata. Also exercise real backing storage and
uninitialized bytes; setting the buffer must not touch its contents.

The result checks the no-buffer capacity, one reserved prefix, and line
byte and flag effects. Live cursor windows remain valid; the inactive
read-floor pointer may reset when the implementation creates a new empty
buffer. A wrong body that skips line setup only on a wide memory stream
must reach the named line-byte assertion. No locks, allocation, external
I/O, or runtime changes are introduced by the trial.

The first proper selection (53284180579) stopped at a Verus `real` binding
collision. Later trials required an explicit `u8` pointer type and an
unsafe block for the owned buffer view. The compile failures and the
rejected selection are not refusals. Run 53286665625 passed the other
five harnesses and all 14 expected refusals but failed the real buffer
image assertion. Run 53288259182 localized it to the replacement address;
the follow-up 53289067090 still failed. Do not narrow the pointer or
stream domain. Setvbuf remains unpromoted, and the unresolved trial and
its controls are removed from the default catalog together. The trial
source is retained at 8a38d77b; group 3 uses isastream instead.

Keep the existing proof-map entry. Scope
and trust remain the native toolchain, valid caller storage with exclusive
access as in `setvbuf`, and the FILE layout in `docs/assumptions.md`.
