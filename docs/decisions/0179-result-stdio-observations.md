# 0179: Credit the complete unlocked stdio observations

**2027-01-01 · Adopted**

The checked bodies already state each pinned musl query's result: the
read/write access flags, line buffering, capacity, pending output, unread
input including pushback, and the current direction. The direction queries
need the initialized buffer only when the flag test does not settle the
answer. The pinned `__fsetlocking` returns zero and changes no policy.

Record I29 for a stable flags or line word, I31 for stable initialized
buffer metadata, I32 for the conditional direction loan, and U3 for loan
erasure. The constant stub needs no stream loan. These queries say nothing
about descriptor availability, future I/O, or transitions in other calls.
Require public postcondition failures from the live read/count/direction
mutants and compare the existing native stdio fixtures on both targets.
