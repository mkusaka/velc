# Check native signal mask and single-call adapters

**2027-01-02 · Result checks**

Compare musl 1.2.6's native routes and operands. `killpg` rejects negative
process groups before the kernel call. `pthread_sigmask` returns an error
number without setting errno, whereas `sigprocmask` returns -1 and sets it.
Both preserve the tail of the old set and clear the three reserved bits
from the kernel's low output word. `sighold` and `sigrelse` must request
exactly one non-reserved signal and the corresponding mask operation.

`sigaltstack` checks the architecture's musl minimum, including the auxv
value and truncation in the C calculation, the validation order and both
pointer operands. `sigsuspend` uses the cancellation-point route with the
native mask size. No signal delivery, stack memory, kernel scheduling or
cancellation effects are inferred. Leave the EINTR retry loop in
`sigtimedwait` and its two callers out of the complete tally: a finite
transcript would not cover all reachable retries.
