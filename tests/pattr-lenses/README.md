# Verified native pthread attribute state

Run make pattr-lenses (also static-tests) with the offline pinned musl.
One C object combines the existing attribute smoke and an exact-memory
test; it is linked statically with both runtimes and as one unchanged
owned PIE. Each ELF requests a 262144-byte stack. The fixture checks the
56-byte initial image, every ordinary scalar field, sizes and errors, all
non-target bytes including the remainder of sched_param, stack base round
trips, and 257 ABI bit patterns/canaries. Opaque patterns are diagnostic
only and never used to create threads or synchronization objects. Nothing
sets a real scheduling policy. ELF bindings remain global/default, without
invented weak aliases, and the C/C++ SDK object bytes match pinned musl.

Actual in-place typed and packed lenses prove failure preserves all state
and accepted setters preserve unrelated bits/fields (barriers overwrite
their whole word as in musl). Packed and scalar getters share the observed
field definitions. The actual initialization builder proves all fields
including reserved zeros after combining the ELF and default stack state.
Wrong cross-field writes and wrong packed shifts must fail before object.
Ordinary and proof-built native objects are byte-identical.

Raw C pointer validity, initialization/lifetime, C wrapper output stores,
physical ELF table mapping, atomic default/probe state, and subsequent
thread creation are trust boundaries. Constant-only destroys are not
counted as state/lifecycle coverage. Other existing workload and pthread
gates are unchanged.
