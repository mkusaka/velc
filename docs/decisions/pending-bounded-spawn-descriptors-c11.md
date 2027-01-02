# Check native spawn descriptor actions and C11 scheduling results

**2027-01-02 · Result checks**

For musl's descriptor-only spawn actions, compare the error branches,
allocation size, published node, links and neighboring fields. The entry
only touches the head and its previous node; the older chain is opaque
and can have any length. Init also accepts untouched head storage. Do not
infer the destroy result or effects from a finite list.

The `fchmod` and `fchown` oracles check the direct syscall and the EBADF
probe/fallback. `fchmod` checks the unchanged path from the shared C
procfd name builder; `fchown` compares the native decimal path to the
pinned musl construction. A negative descriptor does not admit a
successful F_GETFD reply. Neither oracle promises actual procfs access.

C11 `thrd_sleep` forwards to the native nanosleep cancellation point and
maps interruption separately without changing errno. `thrd_yield` ignores
the single raw scheduler result. No scheduling or cancellation effects
are inferred.
