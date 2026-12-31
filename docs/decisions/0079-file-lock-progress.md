# 0079: Follow a blocking FILE acquisition

**2026-12-31 · Adopted**

The FILE lock uses the marked unsigned word, not the signed lock. Move the
call ledger into the common lock invariant so both use the existing shared
steps and the `lock_calls` theorem. The aggregate Room history remains in
place. On the FILE path, `own` registers one ticket; the successful free-word
exchange in `attempt` or `contend` admits it. Marking an owner is not an
admission; park, signal return, wake and release still advance the shared
lock steps. Try-acquire remains anonymous and recursive ownership bypasses
the ticket entirely.

## Premises and scope

For a pending ticket on a suffix without bypass, use weak fairness of final
release, owed wake, a woken retry while free, and the named exchange while
free without sleepers. This proves admission on a live FILE for any number
of contenders, not an unconditional return from `flockfile` or a higher
level operation. A depth decrement is not a release; an owner who never
fully unlocks or abandons the lock violates the release premise. Fork reset
ends the live-lock episode. Recursion is still finite (record 0033).

Velc and musl 1.2.6 can both starve an individual waiter: its owner releases
and wakes it, but retakes the free word before the woken waiter tries the
exchange. Then the waiter finds the word occupied, marks it and sleeps
again. Repeating this schedule needs only two threads, not an unfair choice
of wakee. See musl `src/stdio/__lockfile.c`.

## Checks

The initial x86-64 replay checked the marked invariant and FILE attachment
([52878762203](https://github.com/mkusaka/velc/actions/runs/52878762203)).
Dropping the ticket from the contended exchange is refused at the assertion
that the named ticket was admitted. The [focused x86-64 run](https://github.com/mkusaka/velc/actions/runs/52880523174)
checked that mutation in 28 seconds and ran five Loom cases with six wrong
versions in 19 seconds. The three-thread lock and FILE cases allow three
preemptions; the two-thread cases have no preemption bound, and the depth
case is single-threaded. These searches do not prove liveness.
The [both-target comparison](https://github.com/mkusaka/velc/actions/runs/52880518927)
proved the changed crate and affected units and matched crate, stdio, wait
and thread-sync objects to the signed-lock baseline, in 79 seconds on
x86-64 and 279 seconds on AArch64 for both builds.
