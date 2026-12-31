# Barrier destruction: follow the leaving futex to the destroyer's read

The count draining is not enough. A destroyer that parked at a positive
count needs an actual wake, and a runnable destroyer still needs to observe
zero. A shared destroy also calls the process-wide VM wait after this read.

## Trial and decision

Use the same round history for the `leaving` futex line and the destroyer's
successful `Acquire` load. The departure from 1 to 0 creates an `owing_all`
share; the last participant consumes it only at the wake. Use the word's
address as a name: the caller of that wake need not still own readable
barrier storage. This is a named kernel boundary, not a memory dereference.

The first native trial rejected the atomic waits without the existing
park-loop context ([52864913271](https://github.com/mkusaka/velc/actions/runs/52864913271)).
The first temporal trial reached the intended five fairness failures but
failed to derive the two always-predicates in the good case
([52864914363](https://github.com/mkusaka/velc/actions/runs/52864914363)).
Using the established parking pattern and deriving both predicates from
quiet steps passed 16 items and all five controls in 37 seconds
([52865514657](https://github.com/mkusaka/velc/actions/runs/52865514657)).
The native trust inventory rejected a duplicate standalone wake contract
([52865514421](https://github.com/mkusaka/velc/actions/runs/52865514421)).
Reuse the existing kernel-wake macro contract for the raw address instead.
The first replay of that wrapper rejected a private `open spec` declaration
([52866157124](https://github.com/mkusaka/velc/actions/runs/52866157124));
its address-name helper only needs a local spec. The full temporal suite
passed nine models and 40 controls in 87 seconds on four workers
([52866156435](https://github.com/mkusaka/velc/actions/runs/52866156435)).
Native parity first matched the bytes but failed the linker inventory
([52867213125](https://github.com/mkusaka/velc/actions/runs/52867213125)).
Recording the exact call sites and linker attribute, without relaxing the
scan, passed native verification and baseline object comparisons on both
CPUs ([52868854550](https://github.com/mkusaka/velc/actions/runs/52868854550)).

## Scope and comparison

With no further round, P11 assumes weak fairness of departures (P10),
any owed leaving wake, and a zero observation by
the sole valid destroyer while runnable and still in its wait. The theorem
reaches a successful read, possibly of an older admissible zero. There is
no further blocking on the private return path. It does not prove that
all participants can reach their departures, or individual VM wait progress
for a shared destroyer. No execution length is bounded.

musl 1.2.6's private destroy returns without waiting; the serial return
of its private barrier waits for everyone to leave its stack instance.
Shared destroy waits for the lock count to drain if needed (the last
decrement wakes it) and always calls `__vm_wait`. A missing participant can keep the round
from filling in either library. Overlapping VM pins can deny a shared
zero observation independently of the barrier count.
