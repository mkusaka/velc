# Private-condition doors: distinguish wake from return

A wake removes the caller from the futex queue but has not returned its
call. Record both in the same `Door` history as reclaiming the stack loan.
The signal's count can grow while it is choosing waiters. Its own decrement
hands back the only counting right; after that point the rank can only fall.
A waiter's ready door never has that counting right.

The temporal endpoint is the return of the loan, not C return. Use weak
fairness of a contribution while the door still has outstanding parts,
of an owed wake, of returning a woken caller from the kernel, and of the
caller taking a drained door's loan with the queue empty. The rank is a
natural number with no search bound. The theorem starts from a sealed door;
it does not provide the signal that would open an unselected waiter. Nor
does it compose the notify and withdraw paths or promise reacquisition of
the application mutex.

The controls for this trial allow adding a leaver after sealing or remove
fairness of the kernel return or reclamation. Check the executing history
attachment separately with native `verify wait` and compare its object to
the same base without the proof changes. The first trial matched `wait.o`
on both CPUs but failed to transfer the existing invariant to the stronger
temporal spec ([52914589724](https://github.com/mkusaka/velc/actions/runs/52914589724)).
The repaired proof uses the library's entailment transitivity and invariant
weakening lemmas; it adds no premise to that trial. The [focused run](https://github.com/mkusaka/velc/actions/runs/52915748131)
verified 19 items and refused all eight controls in 45 seconds with four
workers. Each new control fails its corresponding WF1 obligation.

A ready door can be given back without a signal if its waiter wins the
withdrawal race. A sealed count cannot discard a leaver that way. The
history distinguishes these two roles. The selection carries the identity
of its own counter, and the executing `ring_all` requires that counter's
reclamation receipt. `on_open` cannot hand out a receipt from before its
reclamation step; a native Verus control asks for exactly that wrong receipt.
The first attachment trial rejected a nested `Tracked` pattern in erased
Rust ([52916990222](https://github.com/mkusaka/velc/actions/runs/52916990222));
destructure only after taking the tracked tuple.

The composition projects one notification onto its count and its fixed
sequence of selected ready doors. The ready-door fairness premises are
required only after completion of that count; the small projection lemmas
preserve the clock of the parent execution. Reclamation is permanent, so
finite conjunction combines the individual completion times into a point
where the count and every selected door have been reclaimed. This includes
an empty selection. The control that drops fairness for the selected doors
must fail the composition, not the count theorem. In the [native trial](https://github.com/mkusaka/velc/actions/runs/52918827389)
`wait.o` matched on both CPUs and the stale-receipt control failed at its
postcondition. Four Loom cases and their three controls took 66 seconds.
The same run exposed that the upstream execution-witness helpers are private;
the local projection proof unfolds the public temporal predicates instead.
[52926954804](https://github.com/mkusaka/velc/actions/runs/52926954804)
verified 32 door and 18 VM items and refused all 13 controls in 47 seconds
with four workers, including the missing post-counter fairness premise.

The condition gate reuses the existing lock-call ticket. Register it before
retrying; only the successful exchange can admit it. This connects named
admission, under the no-bypass and fairness premises of `lock_calls`, to
joining the list, withdrawing, and notifying. The control drops the ticket
from the successful first exchange. The application-mutex relock is a
separate stage and is not proved by the gate ticket.
