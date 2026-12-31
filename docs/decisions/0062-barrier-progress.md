# 0062: Barrier progress: check the phase futex, not just the count

**2026-12-31 · Adopted**

The count of a full barrier round can reach zero only if its participants
leave. A temporal model that assumes departures does not by itself show
that blocked participants wake or that the destroyer can return.

## Trials

- A count-only Verus-TLA model passed its temporal checks
  ([52858313255](https://github.com/mkusaka/velc/actions/runs/52858313255)).
  The first shipped-code attachment failed two invariant postconditions on
  both CPUs ([52858319455](https://github.com/mkusaka/velc/actions/runs/52858319455)).
  Separating round safety from the history update fixed those obligations;
  the updated `on_look` needed an explicit last-zero argument.
- The phase model records the effect of the actual wait and wake syscalls.
  Its wake obligation is created by publishing the phase and paid by the
  same gate owner before returning the desk. The phase wait explicitly opts
  in to expecting zero and proves `Permission.relaxed()` is empty. A word
  used with acquire-only exchanges still cannot wait on zero. The first
  phase check ran 11 items when the harness expected 12; it was rejected
  despite passing the three fairness controls. Adding the wake-marker
  check passed all 12 items and those three controls in 29 seconds on four
  workers ([52862601350](https://github.com/mkusaka/velc/actions/runs/52862601350)).
- The first phase wrapper verified on x86-64 but Verus and rustc emitted
  different objects ([52862247401](https://github.com/mkusaka/velc/actions/runs/52862247401)).
  [Disassembly](https://github.com/mkusaka/velc/actions/runs/52862538881)
  found two erased `Model` methods emitted by Verus on both CPUs and a
  changed instruction schedule from rustc on AArch64. Inline the spec
  methods as in the other lock models and keep the existing rustc calls;
  the resulting objects match the baseline on both targets
  ([52863275280](https://github.com/mkusaka/velc/actions/runs/52863275280)).
  The full nine-model suite passed 38 controls in 82 seconds on four
  workers ([52863274360](https://github.com/mkusaka/velc/actions/runs/52863274360)).
  Removing loop-context retention did not establish the atomic precondition
  ([52863778574](https://github.com/mkusaka/velc/actions/runs/52863778574));
  use the same loop isolation setting as the existing futex parking proofs,
  with the phase loop named explicitly in the boundary check.
  The model does not prove the entering and leaving waits or the
  destroyer's observations.

## Scope

On the registered, multi-party path, publication and phase wake follow from
P9 alone. Drainage starts from a published round and uses P10 alone: some
participant actually departs whenever the round remains occupied. Neither
premise is a guarantee of individual return. Count one returns the serial
result without registration, publication or wake. The split replay checked
16 items and rejected seven fairness omissions in 37 seconds on four workers
([52870935160](https://github.com/mkusaka/velc/actions/runs/52870935160));
the four publication and wake omissions failed separately from departures.

musl 1.2.6 also needs all participants to arrive. Its private implementation
uses a per-round stack instance; the first participant waits for it to drain
before returning the serial result. Its shared last arrival wakes the count
futex only if `_b_waiters2` is nonzero, then the participants use the VM gate
before returning. Private destroy does not wait. Shared destroy waits on the
lock only if needed and always calls `__vm_wait`. Neither destroy path is
proved here.
