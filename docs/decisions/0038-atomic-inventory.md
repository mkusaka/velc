# 0038: Keep atomic-operation evidence in one source-indexed table

**2026-12-31 · Adopted**

`verification/atomics.tsv` gives each written atomic site a stable row. The
source path is relative to `crates/`. The site number distinguishes repeated
operations on the same receiver in one function; it is not a line number.
A wrapper body records its primitive and a `via` row records the concrete
caller, not another atomic event. Known wrappers include the mutex depth,
owner word, waiter-mark and Arm pause helpers. `$order` denotes a runtime parameter.
For CAS the orders are success/failure; `try_update` uses the same convention.

**Context and trial.** The proofs, liveness models and search harnesses record
evidence at different granularities. We tried a Python source scan next to the
existing `writes.py` checks, instead of adding a compiler or regenerating the
proof tables. The inventory has 493 lexical sites, with 108 initial musl notes
and 60 rows linked to Loom scenarios. A scenario link means the site belongs to the
code exercised by the named scenario, not that every branch was observed.
A dash means no annotation yet, not a finding or an absence of coverage.

**Reference orders.** The notes for the lock families use musl 1.2.6's
source primitives, not Rust order names. `full/full` for `a_cas` means a
locked compare-exchange on x86-64, and LDAXR/STLXR on AArch64 with DMB ISH
on mismatch. `full` for an RMW means the corresponding x86-64 locked or
implicitly locked instruction, and the AArch64 LDAXR/STLXR retry loop.
`full` for `a_store` means MOV plus a locked instruction on x86-64 and
DMB ISH before and after the store on AArch64. A plain volatile access has
no explicit acquire or release instruction. These are descriptions of
`arch/{x86_64,aarch64}/atomic_arch.h` and `src/internal/atomic.h`, not a
claim of a C11 total order. Different implementations are marked as such.

**Decision and evidence.** Use `python3 verification/atomics.py --wrong`.
The initial run took 10.28 s wall time, 3.99 s user time locally. It refused
a missing row, an invented row and a changed order; a synthetic source
change from Release to Relaxed also changed the expected row. Review controls
also retarget mutex words and remove the robust depth reset and Arm pause calls. The existing AArch64
`maps` group runs the checker beside `writes.py`. No shipped input changed.
Reference source: official musl
1.2.6 tarball, SHA-256
`d585fd3b613c66151fc3249e8ed44f77020cb5e6c1e635a616d3f9f82460512a`.
The commit adding this note contains the checker, controls and table.

**Limit and next decision.** This scans checked-in syntax for atomic methods,
known wrappers, Rust fences and listed assembly opcodes. It is not a type
checker or a macro expander: re-exported aliases, new wrappers, new asm forms,
target conditions and indirect calls still need review. It does not count
initializers, kernel accesses or executed events. If new idioms make this
unreliable, collect resolved sites from compiler output instead. Keep edits
in the evidence columns separate from inventory changes.
