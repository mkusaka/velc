# What would justify a production compatibility claim?

A native executable that links is not necessarily an application that works.
A function with one verified branch does not have an end-to-end proof. A good
small-object benchmark need not predict an end-to-end workload. Releases use
separate evidence for those three questions.

## Coverage remaining: one immutable example

[The measured baseline](baselines/musl-x86_64-gaps-760cf9b.json) is for source
`760cf9b631262b6c62debc506cde8cc73e184a93`, Linux x86-64, musl 1.2.6.
Exactly 1,322/1,666 static and 1,324/1,650 dynamic names matched the audited
subset. That leaves 344 static and 326 dynamic names; most are common to both
counts, so **do not add them**. The report maps symbol names to the reference
object and its checksum where possible, and explicitly labels unmatched
or ambiguous provenance. All 1,349 reference archive member instances have
a byte-identical object in the checked original build tree. This is not a
promise about later revisions. To obtain a new report use `make abi-roadmap`.
The new report is in the directory named by `target/velc/latest-audit`.

Largest static gaps at that snapshot (reference source directory, not
implementation effort): math 65, complex math 47, network 44, Linux-specific
43, legacy 24. Source attribution is not a policy to implement old or risky
interfaces unconditionally. Header coverage, object binding/visibility/TLS,
calling conventions, behavioral compatibility and cancellation semantics are
separate dimensions. A name appears only after its actual owner, not after a
linker placeholder is added.

## Release decision

* **Can users build the same thing?** Freeze the exact source, build the default,
  SSE2 and AVX2 configurations, separately unpack an archive, and rerun the
  complete check/application graph. Compare the archived object/ELF inventory,
  verification results, selected provider names, and actual tests. Preserve failed
  attempts. A changed fixture must earn its result on the corrected inputs; do
  not promote an older log for a new implementation.
* **What will the ABI actually do?** Compare strong/weak, aliases, visibility,
  data/TLS sizes and symbol ownership. Link the same C objects, including C++
  declaration/layout checks. For a DSO call, exercise the same application PIE
  using the original interpreter and the owned one. Account for actual upstream
  failures separately from silent passes. A fixture-only adapter (such as an
  isolated timeout signal or a shell-free watch action) is not blanket runtime
  coverage.
* **What is proved?** Keep each property tied to the release objects and named
  live functions; fail tests when a relevant mutant is accepted. Report C pointer
  validity/lifetime, OS and instruction behavior and atomic schedules outside
  the proof. Passing registered init/exit-state tests alone does not establish
  POSIX cancellation of blocking I/O or condition variables. Don't claim
  unrestricted symbol preemption, DNS or arbitrary locales without a gate.
* **Is it faster?** Keep workload, source IDs, compiler, CPU, independent result
  checks, old/old A/A, trial order, medians and dispersion. Measure process RSS
  separately. Compare with both pinned musl and glibc and report known losses:
  microbenchmark improvements alone do not establish a workload win. See the
  original SQLite, allocator and pthread measurements in `benches/`.
