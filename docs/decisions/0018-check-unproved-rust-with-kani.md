# 0018: Check unproved Rust with Kani

**2026-12-28 · Adopted**

**Context.** Some executing code, including AArch64 long-double cases and
system-call adapters, is outside Verus or only has a partial contract.

**Tried and found.** Kani checks against CBMC floating-point arithmetic or
an independent Rust model of musl. For the multi-call syscall group it
replays the same kernel answers, with at most four calls; the condition
queue harness runs six arrivals or departures of three threads. Full-domain
checks and bounded claims are marked separately.

**Good.** Checks the implementation over all inputs in a named domain,
including paths not proved in Verus, and can independently check some that
are. Harness cfgs do not ship.

**Bad.** Kernel stubs, unwind bounds and target choice matter. Some finite
binary128 checks run much longer, and the solver is not a practical way to
check all of its products and quotients here.

**Decision.** Use the pinned AArch64 Kani job for scoped Rust checks with a
wrong version; report limits and keep long harnesses optional. Do not credit
bounded checks or unrelated CPU paths as full results.

**Revisit if** bounds can be removed with an independently verified contract,
or a target-specific harness can check a previously uncovered shipped path.

**Evidence.** [Bounded domains](../../verification/README.md#bounded-checks),
[runner](../../verification/bounded.py), commits `b35f5780`, `67305d8c`.
