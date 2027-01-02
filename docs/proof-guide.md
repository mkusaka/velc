# Proving a change in velc

Start with the executing function and the property you need. A second check of
that same function is useful when it tests a different assumption. Neither a
passing test nor membership in a verified object proves a C entry. See the
[decision](decisions/0001-use-several-proof-tools.md), the [assurance inventory](../verification/README.md)
and the [assumptions](assumptions.md).

## Which tool answers which question?

| Tool | Ask it | Limit in this tree |
|---|---|---|
| Verus | Does this body meet its contract for every permitted input? Are accesses, writes and termination justified? Does an atomic step preserve the invariant? | Only participating code; caller rights, external bodies, the machine and kernel model remain premises. |
| verus-tla | Does a modeled protocol make progress under stated fairness? | The models use shipped transition definitions ([0049](decisions/0049-verus-tla-progress.md), [0050](decisions/0050-reader-writer-and-vm-progress.md), [0062](decisions/0062-barrier-progress.md)); progress of the model is not termination of the C call. |
| Kani | Does the shipped Rust meet the assertion of the harness, including on paths outside Verus? | The full workflow runs each listed harness on its native target; [trusted leaves](../.github/workflows/trusted.yml) run on both CPUs ([0043](decisions/0043-kani-trusted-leaves.md), [0045](decisions/0045-x86-comparison-masks.md)), those of stdio and the ownership leaves on demand ([0044](decisions/0044-kani-stdio-memory.md), [0054](decisions/0054-kani-ownership-leaves.md)). State the oracle or property, input sizes, unwind bounds, stubs and target; do not generalize a bounded result. |
| loom | Can the modeled threads violate an ordering or handoff property? | Two or three threads, often with preemption bounds; it treats `SeqCst` as `AcqRel` here. No claim that every shipped order is necessary. |
| Python litmus search | Does a small memory-model program contradict an ordering assumption? | Enumerates the documented programs and executions, not arbitrary programs or the Linux implementation. |

These checks are in the tree too, each with a narrow scope. The records give
their controls and costs.

| Tool | Ask it | Entry point and scope | When it runs |
|---|---|---|---|
| TLC (TLA+) | Can a composition over several objects and the kernel break a protocol invariant? | [`check.py`](../verification/protocols/check.py): fork across the gates of the library, and the life of a condition across a broadcast; hand-written models, not refinements ([0037](decisions/0037-protocol-model-checkers.md)). The [replay of fork](../tests/protocol/replay.py) and the [replay of the condition](../tests/protocol/condition-trace.py) run selected witnesses, not the whole search, against the built library | Models: pushes to `main`, `check/**` and work branches of the models, and pull requests ([workflow](../.github/workflows/protocols.yml)). Replays: in the test jobs of both CPUs |
| Stateright | Can a protocol with typed phases and payloads reach a bad state? | [`thread-life/`](../verification/protocols/thread-life/README.md): creator, worker, disposer and kernel exit over two generations; one schedule is [replayed](../tests/protocol/replay.py); same limits ([0042](decisions/0042-thread-lifetime-state-search.md)) | As TLC |
| Prusti | Does the same source meet a contract written independently, in another encoding? | [`verification/second/`](../verification/second/prove-mb.sh): two UTF-8 leaves of `velc-mb` ([0039](decisions/0039-independent-rust-provers.md)) and the repeat digit of `velc-regex`; the bounds and status of the decoder, where the bound of the packed state is imported from Lean ([0053](decisions/0053-decoder-proof-split.md)); fields and extents of DNS messages, formats, exponents and other readers of foreign bytes ([0064](decisions/0064-independent-reader-contracts.md)); short decimal integer acceptance, wide scanf scanset parsing on a modeled cursor, and catalogue entry-hit and first-NUL properties ([0091](decisions/0091-scanner-reader-contracts.md)) | The leaves and the repeat digit: pushes to `main` and `work/pv-second-first`, and pull requests to `main`, when they touch the paths that the [workflow](../.github/workflows/second-proof.yml) lists; and every start by hand, with the `scope` selected there. The other scopes: a [stage workflow](../.github/workflows/second-proof-stage.yml), the decoder on `work/pv-second-decoder` and every scope on `work/pv-second-readers-stage*`, when they touch its paths. The short decimal, scanset and catalogue scopes also run on `work/pv-second-scanners-stage*` or by hand via `scanner-readers` |
| Aeneas and Lean | Does a function translated from the same Rust satisfy a theorem stated apart? | [`prove-marker.sh`](../verification/second/prove-marker.sh): the high bit of a pending decoder state, run before Prusti, which relies on it ([0053](decisions/0053-decoder-proof-split.md)); exact DNS name skipping, TZif words, and decimal coefficient steps ([0074](decisions/0074-lean-reader-contracts.md)); the TZ decimal prefix and its 32-bit residue ([0091](decisions/0091-scanner-reader-contracts.md)) | With the decoder: on its branch, on the reader-stage branches, or by hand with `decode` or `all`. The additional Lean contracts: on `work/pv-second-lean-readers-stage*`, with `lean-readers` or `all` by hand, or as part of the full reader-stage run. The TZ decimal prefix proof also runs on `work/pv-second-scanners-stage*` or by hand via `scanner-readers`. DNS section traversal and the restored decoder payload ([0092](decisions/0092-dns-sections-decoder-state.md)) run via `dns-sections` and `mb-resume`; `section-readers` combines them with the scanner scopes on `work/pv-second-scanners-stage-sections*` or by hand. |
| Z3 on masks | Does a mask over a loaded block mark exactly the bytes that the scalar rule names? | [`mask-refinement.py`](../verification/mask-refinement.py): key search and string stop on 16 bytes, lifted by hand on both CPUs ([0055](decisions/0055-loaded-block-masks.md)) | [Full workflow](../.github/workflows/ci.yml), in the assembly check on AArch64 ([0103](decisions/0103-cross-check-gates.md)); otherwise on demand |
| Alive2 | Does LLVM's optimized IR refine its input? | [`verification/alive2-arm.sh`](../verification/alive2-arm.sh): three loop-free ctype functions on AArch64; not MIR, not the assembly ([0040](decisions/0040-alive2-ctype.md)) | On demand |
| Z3 on instructions | Do the bytes in the library do what the entry must? | [`verification/asm/`](../verification/asm/README.md): the entries that its README lists for each CPU, each within the premises that its section names ([0036](decisions/0036-assembly-byte-model.md)) | [Full workflow](../.github/workflows/ci.yml), on the libraries that it built |
| Gappa | Does the rounded evaluation of a kernel stay within a stated error of its exact value? | [`kernel-roundoff.py`](../verification/real-math/kernel-roundoff.py): seven graphs of binary64 kernels over selected domains and, with `--cosh-input`, the direct `expm1` graph for `cosh`; not reduction or full dispatch ([0048](decisions/0048-gappa-kernel-roundoff.md)). The graphs bound rounding; the bound for this branch of `cosh` combines rounding and analytic error. Beside them, exact arithmetic bounds the approximation error of five kernels ([0099](decisions/0099-kernel-approximation.md)), of the small branch of `cosh` ([0100](decisions/0100-cosh-input-bound.md)) and of the Lanczos kernel on [1,2] ([0101](decisions/0101-lanczos-residual.md)) | [Full workflow](../.github/workflows/ci.yml), all of them, on AArch64 ([0057](decisions/0057-gappa-ci.md), [0103](decisions/0103-cross-check-gates.md)) |
| herd7 | Does Arm's own memory model allow a bad outcome for the instruction families that the build emitted? | [`herd.sh`](../verification/weak/herd.sh): small litmus programs of one to three threads; exchanges as one successful exclusive pair, futex compares as fragments; not the compiler, the wait queue or the whole library ([0059](decisions/0059-arm-litmus.md)) | [Full workflow](../.github/workflows/ci.yml), a job of its own on fragments from the native AArch64 build |
| Shuttle | Can longer or larger sampled schedules break protocol logic under sequential consistency? | [`orders.py --shuttle`](../verification/orders.py): scenarios with up to eight threads over the functions extracted as for loom, random and PCT schedules at a fixed seed; samples only, no weak memory ([0060](decisions/0060-shuttle-orders.md)) | [Full workflow](../.github/workflows/ci.yml), on AArch64 with the proofs |
| Vacuity checks | Can a caller meet the precondition, and does the body refuse a false postcondition? | [`vacuity.py`](../verification/vacuity.py) checks scalar ctype ([0034](decisions/0034-ctype-vacuity.md)); [`vacuity-pthread.py`](../verification/vacuity-pthread.py) checks 41 pthread attributes ([0052](decisions/0052-pthread-vacuity.md)) or 15 spawn entries (`--spawn`); [`vacuity-callers.py`](../verification/vacuity-callers.py) checks selected native callers, and [`vacuity-spin-call.py`](../verification/vacuity-spin-call.py) reaches the x86-64 spin unlock with a native caller. [`vacuity-inventory.py`](../verification/vacuity-inventory.py) compares named coverage with the proof map; [`vacuity-smt.py`](../verification/vacuity-smt.py) is a limited diagnostic replay | On demand |
| ELF alias identity | Does a public alias select the definition whose contract was audited? | [`ctype_aliases.py`](../verification/asm/ctype_aliases.py) checks scalar locale aliases; [`wctype_aliases.py`](../verification/asm/wctype_aliases.py) checks wide locale aliases or legacy and equality aliases (`--legacy`) in the owning artifacts | Directly on demand or in the assembly job |
| cvc5 | Does a second solver answer UNSAT to Verus queries in its own encoding? | [`solver-cross.py`](../verification/solver-cross.py) compares raw primary replies and function receipts; does not match obligations or independently check lowering ([0098](decisions/0098-cvc5-cross-check.md)) | On demand |
| Disjoint bulk copy | Do selected machine-code blocks agree with a portable byte snapshot? | [`copy_bulk.py`](../verification/asm/copy_bulk.py): hand-lifted AArch64 loop and x86-64 REP byte step with valid disjoint ranges and checked blocks; excludes dispatch and overlap | On demand |

The elective `mb-resume-fields` scope checks the whole saved continuation
state on the packer's domain, not just its payload; the raw C conversion entry
is outside this proof ([decision](decisions/0110-decoder-continuation-state.md)).

The elective `regex-count` scope checks the loop that reads a repeat count of
`regcomp`: the maximal digit prefix, its value and cursor, or the refusal above
255 ([decision](decisions/0120-pattern-reader-trials.md)).

The following are still trial questions, not checks of this tree. When a trial
lands, move its row up with a checked-in entry point, scope, negative control
and cost. Prefer an upstream release pinned with a checked digest; read
that version's documentation and check its license. A proof tool or harness
must not add code to a shipped object. The [herd7 spot checks](weak-memory.md#how-far-the-test-goes)
by hand are historical evidence; the herd7 row above is the check of this tree.
GenMC was tried and not adopted ([0063](decisions/0063-genmc.md)).

| Candidate | Ask it |
|---|---|
| Miri | Does executed unsafe Rust violate the interpreter's aliasing, provenance, initialization or race rules? |
| Aeneas and Lean | Can the remaining parsers be checked through their borrowing and raw memory boundaries? An extraction alone proves nothing. |

## Order of work

1. **Specify the C behavior first.** Read the relevant C and POSIX clauses and
   the musl 1.2.6 implementation. Separate guarantees, unspecified behavior,
   caller obligations and any [recorded difference](porting/musl-differences.tsv).
   Include error paths and target-specific behavior. Write an oracle independent
   of the implementation where possible.
2. **Start at the raw entry.** Put the entry in `verus!` where supported. Require
   only storage and rights the C interface promises, only on the branches that
   need them. A NUL-terminated string is not a readable maximum-size buffer;
   a zero-length operation must not borrow bytes it does not access. Keep any
   extra condition at the internal helper and prove it from the entry, or
   explicitly narrow the checked claim without narrowing the C API. For
   cross-unit calls check `linked!` and `defined!` against the same contract.
3. **Prove the loop and its end.** Track the processed prefix, the remaining
   readable or writable range, the result so far and the untouched frame.
   Supply a decreasing measure for loops whose termination you claim. Name
   approved open-ended loops and why they can continue (for example, the
   resolver's receive loop under [I5](assumptions.md#what-comes-from-c-callers-files-and-the-network)).
   For a blocking protocol, distinguish safety and wakeup debt from progress
   under fairness. Do not prove a call ends by assuming the kernel lets it.
4. **Make a wrong version fail.** Check the original passes, then change one
   behavior or claim. Require the intended diagnostic, including a specific
   ownership or lifetime error if compilation is meant to reject it. An unrelated
   parse, type, resource or precondition failure does not count. Check that
   the disputed path is reachable; a contradictory precondition can make a
   theorem vacuous. Record the bound and failure reason.
5. **Claim precisely what is checked.** The x86-64 build checks every anchor
   in [coverage.json](../verification/coverage.json) against its own Verus
   reports. Use live x86-64 anchors there; for AArch64-only proofs use the native
   reports and [per-target proof map](porting/proof-map.tsv), not an anchor
   missing from x86-64. Check the [entry table](porting/entries.tsv) against
   emitted objects. Claim the established property, not the entire function;
   bounded and sampled results are separate evidence.
6. **Expose and review trust.** Identify the leaf, exact contract and reason
   in the hand-reviewed [trust annotations](porting/trust-annotations.tsv);
   see the [annotation keys and digests](../tools/ledger/README.md#annotations).
   The ledger and its summaries are generated from inputs including those
   annotations. Inspect `--changes`; pins change only after review of the
   source and candidate manifest. Do not hand-edit derived tables or refresh
   pins to silence a gate.

## Patterns to copy

- [Wide memory entries](../crates/velc-c/src/wchar.rs) and [their implementation](../crates/velc-bytes/src/wmem.rs):
  check the extent before borrowing a `Cells` view. `first` relates the cursor
  to the already-searched prefix and decreases `n-i`; `cmp` distinguishes the
  targets' ordering. The C storage association still needs caller trust.
- [Two-Way matching](../crates/velc-string/src/verified_find.rs): prove the
  eliminated candidates and safe forward jumps before claiming the first match;
  byte windows and NUL-terminated views are not interchangeable.
- [Linked contracts](../crates/velc-base/src/contracts.rs): share type, ABI and
  contract across objects; use erased `Tracked` rights, not a second executable
  wrapper. The build checks the edges the individual compilers cannot see.
- [Semaphore steps](../crates/velc-sem/src) and [progress](../verification/liveness/sem.rs):
  check atomic transitions with the invariant and reuse the transitions in the
  model. [History](../crates/velc-lock/src/history.rs) is the corresponding pattern
  for locks. Name the futex and scheduler premises separately.

## Review traps

| Trap | Check before requesting review |
|---|---|
| The contract asks for more memory than C grants. | Check empty, short, early-stop and failure paths against the C extent, not the helper's convenient extent. |
| One CPU's proof gets credit on both. | Trace target selection and `cfg` through the *native* entry; name the architectures separately. |
| An anchor exists but the entry cannot reach it. | Trace the real call path, including aliases and alternate branches; a name in a verified object is not enough. |
| The wrong version is rejected for another reason. | Read the verifier location and diagnostic and independently check that the positive variant passes. |
| An index guard leaves a panic path in the object. | Check the emitted dependencies too; a proven range or source guard alone does not remove a compiler-emitted panic edge. |
| A step is credited as an aggregate output proof. | Relate all steps to the final result and track the frame, or claim only that step. |

## Commands and cost

From the repository root, the Python litmus check needs no verifier. The
boundary commands inspect trust (the second writes a **candidate**, not pins).
Check expected source changes even if the pin check rejects an unreviewed edit.

```sh
python3 verification/weak/litmus.py
python3 verification/boundary.py --changes
python3 verification/boundary.py --preview > review-candidate.json
```

On native Linux x86-64, after [bootstrap and references](../README.md#build-and-check):

```sh
source tools/env.sh
python3 verification/mutants.py core
make check
make evidence
```

On native Linux AArch64, use the work, references and verifier directories from
[the AArch64 setup](aarch64.md#build-and-check), which assigns `WORK`, `REFS`
and `VERUS`. `verify` runs the maps and proofs, including
liveness, loom, Shuttle and the litmus and view checks. `bounded` is Kani and
needs the bounded references. Build first for the object-based checks.

```sh
tools/aarch64/check.sh "$WORK" "$REFS" "$VERUS" build verify bounded
```

For a focused Actions run from a pushed `work/*` branch:

```sh
bash tools/lab/run.sh x86_64 mutants core
bash tools/lab/run.sh aarch64 bounded wait::queue_keeps_the_order
bash tools/lab/run.sh x86_64 bounded wait::queue_keeps_the_order
bash tools/lab/run.sh aarch64 orders mutex2
```

A named loom test runs with the wrong versions paired with it; omit `mutex2` to
run the whole orders suite. These are work checks, not release evidence. The [full workflow](../.github/workflows/ci.yml)
runs separate verify, mutant, test and bounded jobs. The proof map reads the
native harness lists, not a verdict inherited from another architecture. In
[run 52839832776](https://github.com/mkusaka/velc/actions/runs/52839832776),
x86-64 verify took about 7½ minutes, AArch64 verify about 12 minutes, and
AArch64 bounded about 18 minutes (job elapsed times, not per-function budgets).
The native x86-64 work run checked 90 harnesses and refused 102 wrong
versions in 10m22s (10m45s with job setup; [53202056042](https://github.com/mkusaka/velc/actions/runs/53202056042)).
The expanded suite uses two x86-64 shards and three AArch64 shards. The
landing gate checks that successful shards cover the entire native default
and every applicable wrong version on each target.
The default Python litmus search takes seconds; its `--long` sweep is documented
as about half an hour. Some [long Kani harnesses](../verification/README.md#bounded-checks)
can take up to an hour each. Measure new checks on four cores: keep added
push-time work under five minutes, move longer sweeps off the push path, and
report scope, controls and measured cost with the result.
