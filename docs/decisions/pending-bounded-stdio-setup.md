# Trial: native setvbuf buffer setup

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
image assertion. Keep that check and distinguish address, capacity and
read-floor diagnoses.

Keep the proof-map entry unchanged until both native targets pass. Scope
and trust remain the native toolchain, valid caller storage with exclusive
access as in `setvbuf`, and the FILE layout in `docs/assumptions.md`.
