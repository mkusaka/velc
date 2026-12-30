# Test policy

Use the same native input and the pinned musl 1.2.6 reference wherever the
interfaces allow it. Confirm the actual provider. Report results per target
and link mode; unsupported, excluded, equal failure and equal success are
different outcomes. Tests complement the [proof guide](proof-guide.md);
none establishes unqualified compatibility.

| Check | Use it for | It does not establish |
|---|---|---|
| Differential | Observable results, error state, writes and side effects on paired inputs. | Equality on untested inputs or schedules. |
| Guard pages and canaries | Faults across page ends or starts, bounds on writes and untouched output bytes. | Object-level provenance or that all reads within a mapped page are allowed by C. |
| Fuzz and corpus replay | Discover and keep important foreign-input cases; replay with the shipped library. | Completeness from coverage or a clean search. |
| Upstream suites | Independent API expectations on the original cases; keep known upstream failures visible. | Coverage of all APIs, inputs or platforms. |
| Applications | End-to-end link, loader and workload behavior; for interpreter parity use the same PIE. | Equivalence outside the tested profiles, especially with fixture substitutes. |
| Contract and ABI checks | Boundary behavior, layouts, calling convention, symbol metadata and ownership. | A proof of an external body or full compatibility from a matching symbol list. |
| Mutants and wrong versions | Sensitivity of a proof, gate or test to the change it claims to detect. | Detection of every other error; scheduled mutation-survey survivors are leads, not necessarily defects. |
| Concurrency search | Schedules, memory-order witnesses and wakeup/lifetime behavior within the harness. | Unbounded safety or progress, or kernel behavior outside its model. |
| Timing and size | Paired workloads against musl and the prior candidate, and representative linked footprints. | A universal speed or code-size claim. See [measurement rules](implementation-policy.md#how-to-change-it). |

## Pick checks for the change

These are development checks, not substitutes for the landing gate.

| Change | Run at least |
|---|---|
| Parser, string or copy loop | Differential including boundaries and errors, guards or canaries, relevant saved fuzz inputs and proof controls. |
| C entry, alias, contract, layout or unit move | Object comparison, ABI/provider and contract checks, native caller fixtures; use the affected static, PIE and dynamic link modes. |
| Thread, atomic order or lifetime | Native synchronization regression, relevant bounded schedules or litmus tests, and proof/model controls for the actual transition. |
| Allocation, startup or I/O | Differential and applicable failure injection, upstream or application workload; size and timing for hot paths. |
| Speed, size or code generation | All applicable behavior/proof controls, matched A/A and before/after timing, linked sizes and provider checks on both CPUs. |
| Proof-only or harness change | Positive case, wrong version and evidence checks; compare runtime objects, ELFs and ABI. Proof inputs and packaged evidence may change. |

## Controls and exclusions

Change one relevant condition, run the same harness and verify the precise
assertion or proof diagnostic. For example, a wrong-provider test must reach
provider validation and fail there, not fail because the executable cannot
start. Preserve the passing control and inspect both outcomes. An expected
ownership or lifetime compile error can be the control; an unrelated compiler
failure, timeout or skipped branch does not count. Keep the reason and
reproducing command with the test.

[Fuzzing](../tests/fuzz/README.md) separates shrinking coverage corpus from
fixed regressions. Push CI replays saved cases; the [fuzz workflow](../.github/workflows/fuzz.yml)
searches for new ones. Check [exclusions](../tests/fuzz/exclusions.tsv) against
musl or a [recorded difference](porting/musl-differences.tsv) before adding one.
Do not exclude a case just to erase a mismatch or assume an excluded case
passed. Check the [published comparison scope](compatibility-and-measurement.md)
before generalizing an application result.

## Run and land

On native Linux x86-64 after [bootstrap and references](../README.md#build-and-check):

```sh
make quick-check
make differential audit contracts negatives
make check applications
python3 tests/fuzz/run.py check  # validate the lists, not a replay
bash tests/fuzz/x86.sh replay strtod --shipped --velc target/velc
```

On native Linux AArch64 follow [the setup](aarch64.md#build-and-check) in the
same Bash shell to assign `WORK`, `REFS` and `VERUS`. For proof commands and measured CI
costs see the [proof guide](proof-guide.md#commands-and-cost).

```sh
tools/aarch64/check.sh "$WORK" "$REFS" "$VERUS" build abi base threads
```

Use [work tasks](../tools/lab/work.sh) in the [work workflow](../.github/workflows/work.yml)
for targeted CI. The integrator uses a `check/*` branch for
[full CI](../.github/workflows/ci.yml) on the exact candidate SHA. Before main,
require independent review and green full CI on both CPUs,
including its expected verify, native test, ABI, contract, bounded, application
and wrong-version jobs. A green work run, an unchecked prose run or a pass on
another SHA does not qualify as full evidence. A release adds the separate
[release criteria](release-criteria.md).
