# Process-shared mutex and condition variables (Linux x86-64)
Ordinary, recursive and error-checking mutexes and POSIX conditions support
PTHREAD_PROCESS_SHARED. Private conditions still use their process-private
wait queue. Shared conditions use only in-object integer state: sequence,
waiter count, destruction marker and clock. Mutex words and condition fields
used across processes agree with the pinned musl ABI; no user-space wait-list
pointer is published for a shared condition.

One SDK-compiled fixture runs under reference/candidate native static and
a single unchanged PIE with its interpreter exchanged. Each parent has two
children sharing only a newly-created memfd; one accesses a different virtual
address after fork, and the other execs each provider's static image in turn.
Checks cover guarded predicates and visibility across 128 broadcasts on each
of two clocks, nested locks and ownership errors, absolute deadlines, mutex
reacquisition and destruction after a broadcast with no new entrants.

The proof checks the actual attribute decoder, owner/count decisions, futex
opcode/clock, bounded registry increment and final destruction wake. Caller
object lifetime/alignment, Linux shared mappings, hardware atomics and futex
linearization are boundaries, not a full concurrent refinement or fairness
proof. Non-PI robust mutex recovery has a separate tests/robust gate. Non-robust priority
inheritance has a separate tests/pi-mutex gate. Cancellation points and recovery of an abandoned condition wait are not implemented. As with the
reference, the shared generation is a 32-bit word, not an unbounded counter.
