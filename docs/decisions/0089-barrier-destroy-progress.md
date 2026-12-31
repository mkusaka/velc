# 0089: Barrier destruction: follow the leaving futex to the destroyer's read

**2026-12-31 · Adopted**

A destroyer can leave its futex queue after a signal. If it stays in the
queue after the count drains, it needs a wake. Once out, it still needs
a zero observation. Shared destroy then calls the process-wide VM wait.

## Trial and decision

Use the same round history for the `leaving` futex line and the destroyer's
successful `Acquire` load. The departure from 1 to 0 creates an `owing_all`
share; the last participant consumes it only at the wake. A private wake
uses the word's address as a name even after its storage is gone. A shared
wake must resolve the backing mapping, so it borrows the caller's VM pin
through the syscall (F7). Neither wake dereferences the word in Rust.

The first native trial rejected the atomic waits without the existing
park-loop context ([52864913271](https://github.com/mkusaka/velc/actions/runs/52864913271)).
The first temporal trial reached the intended five fairness failures but
failed to derive the two always-predicates in the good case
([52864914363](https://github.com/mkusaka/velc/actions/runs/52864914363)).
Using the established parking pattern and deriving both predicates from
quiet steps passed 16 items and all five controls in 37 seconds
([52865514657](https://github.com/mkusaka/velc/actions/runs/52865514657)).
Reused the kernel-wake macro after the trust audit rejected a duplicate
([52865514421](https://github.com/mkusaka/velc/actions/runs/52865514421)); the
raw-address helper needs only a local spec ([52866157124](https://github.com/mkusaka/velc/actions/runs/52866157124)). The full temporal suite
passed nine models and 40 controls in 87 seconds on four workers
([52866156435](https://github.com/mkusaka/velc/actions/runs/52866156435)).
Native parity first matched the bytes but failed the linker inventory
([52867213125](https://github.com/mkusaka/velc/actions/runs/52867213125)).
Recording the exact call sites and linker attribute, without relaxing the
scan, passed native verification and baseline object comparisons on both
CPUs ([52868854550](https://github.com/mkusaka/velc/actions/runs/52868854550)).
The review repaired Loom's macro lookup, named return and destroy control.
The three barrier cases and five controls passed in 40 seconds
([x86-64](https://github.com/mkusaka/velc/actions/runs/52874254084));
the [AArch64 replay](https://github.com/mkusaka/velc/actions/runs/52873193956) also passed. The preemption bounds are 4, 2 and 4 for `barrier2`, `barrier3` and `unmap2`.
Both Acquire loads are inventoried; [5,000 native cases and the shifted-address control](https://github.com/mkusaka/velc/actions/runs/52880051859) checked the nonzero leaving offset.
Pass the pin separately from the raw address. The first two variants failed
AArch64 parity ([tuple](https://github.com/mkusaka/velc/actions/runs/52874566456),
[separate](https://github.com/mkusaka/velc/actions/runs/52876313559)); computing
the single-party guard without the futex route restored identical objects
on both targets ([52877383359](https://github.com/mkusaka/velc/actions/runs/52877383359)).
On the FILE-ticket base, a wrong gate futex command exhausted the solver
inside the acquisition loop ([52912916746](https://github.com/mkusaka/velc/actions/runs/52912916746)).
Check the same command in `park_gate`: both CPUs refused all 85 wrong versions
at `--rlimit 50` ([52913980324](https://github.com/mkusaka/velc/actions/runs/52913980324)).
The native comparisons matched the baseline objects on both CPUs
([52914306911](https://github.com/mkusaka/velc/actions/runs/52914306911));
that run then found the missing `park_gate` in the Loom extraction list.

## Scope and comparison

P9 gives publication and phase wake; the destroy theorem starts after
publication (or at an unused barrier) and needs P10 for departures and
P11 for an owed leaving wake. P11's read fairness applies only while the
barrier stays drained, no leaving sleeper remains and the sole valid
destroyer still needs its first zero. POSIX caller validity and exclusion
of new users are not model predicates; `quiet` excludes new fills only.
A zero can come from an earlier admissible write. Private return has no
further wait; the shared VM wait is not proved. There is no trace bound.

musl 1.2.6's private destroy returns without waiting; the serial return
of its private barrier waits for everyone to leave its stack instance.
Shared destroy waits for the lock count to drain if needed and always calls
`__vm_wait`. A missing participant can prevent a fill in either library.
Overlapping VM pins can delay VM-count zero independently of the barrier read.
