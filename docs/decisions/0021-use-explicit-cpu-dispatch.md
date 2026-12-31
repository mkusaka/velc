# 0021: Use explicit CPU dispatch

**2026-12-30 · Adopted; IFUNC unsupported**

**Context.** x86-64 memory operations can use wider vectors where the
processor and kernel support their state. A ceiling must not force an
unsupported instruction.

**Tried and found.** Explicit bounded-vector dispatch was compared before
and after in the historical hot and rotating suites. It improved some
aligned equal comparisons and overlapping moves, but many small calls
still lagged the speed reference. The shipping build checks default,
SSE2 and AVX2 ceilings; the ELF archive checks reject IFUNC rather than
silently giving it ordinary-function semantics. No IFUNC timing trial or
original selection rationale was recorded in the cited sources.

**Good.** Capability checks and fallback are explicit; verification can be
run with independent profile ceilings without assuming the host ISA.

**Bad.** Dispatch has a runtime cost. CPUID consistency and saved extended
register state remain trusted; workload results depend on thresholds.

**Decision.** Use explicit dispatch where needed; do not add IFUNC to an
archive or image whose admission and archive tools do not support it.

**Revisit if** a measured alternative preserves fallback, early startup,
linking and proof scope in every supported mode and wins on native tests.

**Evidence.** [Measured dispatch trial](../../evidence/dispatch/README.md),
[CPUID assumption I17](../assumptions.md#what-comes-from-c-callers-files-and-the-network),
[archive restrictions](../assumptions.md#calls-between-units),
[profile build](../../tools/build.sh), [memory dispatch](../../crates/velc-mem/src/lib.rs).
