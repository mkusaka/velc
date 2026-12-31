# Tie the plain mutex loan to its releasing write

The plain mutex's invariant already moves the allocation loan and the owner's
waiter-count base together. Bind that pair to the write that freed the held
word. A new owner can open the pair only when its acquiring CAS actually read
that write, or the initialized word. A contending waiter can mark a held
word, not replace a free owner's publication. Recursive acquisition keeps the
old owner's right; it does not open a second loan.

The atomic contracts for `seen::exchange` and the raw releasing `swap_at`
record direct read and release stamps on the existing thread-local `Eyes`.
Do not add an ABI argument or another trusted body. The last-owner litmus
fixes the reads-from chain in a two-word, three-thread, seven-operation
program; weakening either endpoint admits an older payload in the C11 and Arm
models. The mutex proof controls substitute an older read stamp or publish at
the predecessor of the releasing exchange.

The waiter count still uses the separate carried view and the existing
machine-order guard. No single-order theorem for the two words, raw C data
behind a mutex, robust or PI mutex handoff, or stronger kernel premise follows.
At destruction the unique lifetime right reclaims the allocation under the
existing conditions, not by creating an owner or granting a fresh view.
