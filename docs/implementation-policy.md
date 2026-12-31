# Implementation policy

Aim for parity with musl 1.2.6 in behavior, speed and linked size on native
Linux x86-64 and AArch64. This is a goal, not a current compatibility claim.
Use musl as the compatibility oracle; glibc is a secondary speed reference
and can serve as an independent test control. Do not strengthen observable
caller obligations or add behavior-changing trust beyond what musl relies
on. Separately justify Rust and toolchain assumptions that musl does not
need, such as erasure of ghost arguments. Name the premise, scope and evidence;
document behavior exceptions in [the difference table](porting/musl-differences.tsv).

## What to implement

- Port musl one to one when its steps, boundary behavior and cost fit. Use
  C and POSIX to identify what callers can rely on and what is unspecified.
  Do not port an undefined-language idiom as Rust, depend on invalid caller
  storage, or copy a known defect merely to match it. Prefer an equivalent
  Rust implementation if it is easier to verify or measurably better;
  characterize any observable difference and test it separately.
- Follow the [assignment and dependency rules](structure.md). Keep an entry
  with its real provider; do not create a public call or link dependency just
  to share code. Preserve optional hooks and public replacement behavior.
- Minimize `unsafe`; state its safety condition where used. Give raw bridges
  the smallest explicit contract, with assumptions at the actual boundary.
  Keep ordinary index, overflow, unwrap and diagnostic failures out of the
  shipped objects. Check emitted code: a range proof alone does not remove a
  panic edge. Use the [proof guide](proof-guide.md) for rights, trust and pins.
- Preserve C ABI, visibility, symbol names and aliases, including weak aliases
  and archive membership. Use the actual raw entry and shared linked contracts
  as described in the [structure](structure.md#entries). Name and check the
  contract, fallback and selection of each CPU-specific path separately. A
  proof or result for one target says nothing about the other.

## How to change it

1. Pick a complete vertical slice: C entry, logic, raw boundaries, evidence
   and tests. Record current output, trust, linked size and affected workloads
   before changing it.
2. Implement against the reference, prove the path and exercise a wrong
   version. Keep moves, proof-only changes, behavior fixes and optimizations
   distinct in commits so each can be reviewed and measured. Proof-only and
   verification-tool changes keep the runtime objects, ELFs and ABI unchanged
   on both targets; reviewed inputs and packaged evidence may change.
3. Compare before, after and pinned musl on both native CPUs. Use matched
   inputs and link modes, verify the provider, and read linked size as well as
   object/section size. Repeat with alternate link layouts and identical-binary
   A/A controls when timing moves; compare dispersion, not just a single
   median. Recheck previous wins and reject unexplained regressions. See the
   [measurement method](../benches/README.md) and [AArch64 benchmarks](../benches/aarch64/README.md).
4. Run the [test policy](test-policy.md) gates. Record a trial or choice in
   [the same change](decisions/README.md): what ran, what failed and why the
   choice stands. Write public comments for the constraint or reason that is
   not obvious from the code. Commit messages should identify the scope and
   why it changed, in English, without private operational details.
