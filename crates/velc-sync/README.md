# Linux x86-64 static reader/writer locks

These entry points implement the 56-byte native musl rwlock and the eight-byte
attribute object. Acquisition applies a checked owner-count transition before
an atomic compare-exchange. After a bounded spin, the waiter marks a possible
sleeper and parks using FUTEX_WAIT_BITSET with an absolute real-time timeout.
The final release clears the owner state and wakes potential waiters. A
timeout can leave a harmless extra wake marker. Invalid destruction, unowned
release or use after object lifetime is outside the valid C domain.

The numeric state machine proves conflict exclusion, the maximum reader
count, preservation of holder count across wait announcement, final release,
pshared values, timeout validation and kernel result interpretation. It does
not certify hardware ordering, fairness, syscall effects, cancellation,
process or thread lifetime. A direct static differential test also exercises
process-shared mappings, three writers and two readers under actual kernel
contention. This is not support for the full pthread API or pthread_create.
