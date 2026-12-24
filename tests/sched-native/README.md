# Native scheduler frontends

Run make sched-native (also static-tests) with the offline pinned musl
reference. The same bounded C fixture runs against musl and velc statically
and from the same owned PIE. Only an owned ephemeral child uses the new
calls, with one voluntary yield and read-only scheduler queries (PID zero
or its own PID; a negative invalid PID tests EINVAL). It validates interval
field bounds, permitted CPU, priorities and unchanged errno on success;
live CPU placement and observed interval are deliberately not compared
across processes. No scheduler policy, nice, affinity, clock or ownership
settings are modified. Synthetic buffers exhaust all byte values and check
every prefix length from zero to the whole cpu_set_t. GNU and strict C/C++
SDK objects match pinned musl bytes. The gate requires two independent
wrong-code mutants to fail proof compilation.

The actual CPU byte-slice loop is verified to accumulate the bit count
modulo the native C integer width; converting a valid C buffer to the slice
and the raw kernel ABI are trusted. sched_getcpu uses the native kernel
syscall rather than the optional musl vDSO optimization. The pinned musl
sources for sched_getparam, sched_getscheduler, sched_setparam and
sched_setscheduler unconditionally return ENOSYS, so the candidate neither
exposes fake implementations nor silently enables policy changes.
