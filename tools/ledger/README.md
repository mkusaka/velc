# Ledger of trusted code

`ledger.py` lists every place in `crates/` that the reader has to trust:
[trust-ledger.tsv](../../docs/porting/trust-ledger.tsv), with
[counts](../../docs/porting/trust-summary.md). It needs Python 3 (used with
3.13 and 3.14) and the pinned Rust toolchain; no unit is compiled and Verus is not run.

```sh
tools/ledger/ledger.py            # write the ledger and the counts
tools/ledger/ledger.py --check    # fail if they or an annotation are out of date
tools/ledger/ledger.py --keys regex sem    # keys and digests for annotations
tools/ledger/test.py              # the tests of the tool
```

After a change in `crates/` the ledger has to be written again, also if only
lines moved.

## How it reads the source

`src/` parses each file with `verus_syn`, the parser of the pinned Verus release
(`dependencies/syn` at `fb5279106582f89d3b3124a4650f55c31780443c`; the package
0.0.0-2026-12-06-0432 has the same `src`). So `verus! { ... }` is read by the
grammar that verifies it. The contents of other macros are read as items,
statements or expressions. A `macro_rules!` body counts once, with `$name` as a
name, for the targets on which the macro is used.

The tool stops if it cannot parse a file, if a `cfg` or a module is unknown to it, and
if an `unsafe`, `asm!`, `external_body`, `assume` or similar word in the tokens
of a file is not part of a construct that it listed.

The dependencies are `verus_syn`, `proc-macro2` and `quote` (MIT or Apache-2.0)
and `unicode-ident` (MIT or Apache-2.0, and Unicode-3.0), pinned in
`Cargo.lock`. Nothing that is shipped uses them.

## Columns

| column | meaning |
|---|---|
| `units` | compiled objects that include the file; `unit@target` if not on both targets of the row |
| `arch` | `common`, or the only target that compiles the place. The denominator of a target is its own rows and the common ones |
| `context` | `shipped`, or what the code exists for: `ghost`, `kani`, `test`; `unbuilt` if no unit compiles it |
| `flags` | build flags without which it is not compiled |
| `operations` | what the block does. A question mark means that a type which the tool does not see decides |
| `required safety condition` | the `SAFETY` comment, `# Safety` section or `requires`; empty means that none is written. `stated in` says which |
| `external input` | what reaches this place; `component: ...` is only a statement about the whole component |
| `verus` | see below |
| `class` | what kind of argument the place needs: A index, length or capacity; B provable after restructuring; C1 safety between threads; C2 progress; D trust boundary (assembly, system call, C callback, pointer of the C caller). `A+D` needs both |
| `provable` | whether a proof is possible at all, and why; see below |
| `basis`, `confidence`, `decided by` | why; `machine`, `reading` or `proof attempt` |
| `checked by` | tests, fuzzing and mutation that ran the function around the place; see below |

`unknown` means that no rule fits. A class says nothing about whether the place
is proven, and a failed proof is no reason for class D.

Two rules look past the place itself. A call of an internal function whose
unsafe code only makes a system call is class D, like the call it stands for;
what the kernel is asked to do is still up to the caller. Such a function may
also call another one of this kind. If it has no unsafe block, because it runs
what it is given, only an annotation of its contract with `boundary: kernel`
and nothing more can say so, as long as it fits the function. An internal
`unsafe fn` asks its callers for what its body needs, so it has the classes of
the places in its body once all of them are judged, with confidence `medium`.

A thin C entry must make one call with unchanged arguments. To carry the C
boundary across it, the two functions must have the same parameter names and
type spellings in order and the same nonempty safety condition. The call and
the origins of the parameters are judged together. A trusted target or missing
or unknown body obligations stop this rule. The cancellation bridge has
different wording; its call is judged by a digest-bound annotation, not by
the numeric types.

`verus` is about the function around the place, not about its component:

- `body proven`: the function is in `verus!`, and every unsafe function that the
  block calls has a `requires` clause. Proven is what these clauses say. They
  often speak of an index only and leave the validity of a pointer to the text.
- `partly`: the function is in `verus!`, but it assumes something, or an unsafe
  function that it calls, or itself, has no `requires`, so that Verus never saw
  the safety condition.
- `model only`: ordinary Rust, of which a contract elsewhere is a model. Only an
  annotation can say this.
- `external_body trusted`, `assumption trusted`: Verus believes it.
- `unverified`: all other code, also in a component that passes Verus.

`provable` follows from the kind of operation and says nothing about whether
somebody tried. If a place holds several facts, one that Verus can prove decides.

- `verus`: provable in the shipped code with the pinned Verus. An index into the
  buffer of the C caller is, under a `requires` for the buffer.
- `other`: needs the method that is named, such as Kani, loom or a comparison.
- `boundary`: no proof from this source is possible, because the fact is the
  promise of the C caller, the kernel, the processor or whoever is named.
- `unknown`: no rule decides and nobody read it.

The work that is left for Verus is `verus` without `body proven`; the counts
have it for each target.

These are read from the source. That the proofs pass is the result of
`tools/aarch64/verify.py` and `tools/build.sh`.

## Checks at run time

Each tool that runs the code writes one file `docs/porting/checks/TOOL.tsv` with
the columns `place`, `tool`, `check`, `result`, `note`. `place` is
`crates/velc-X/src/F.rs:function`, with the function as in this ledger; it need
not have a row here, but an unknown one is an error. `result` is `ok`, `found`
(the note says what), `not-executable` (the note says why), `survived`, `equal`
or `undecided`. The column `checked by` lists the checks by tool, with every
result but `ok` in brackets and without `not-executable`. It is evidence for the
function and no proof: no other column and no count of proofs depends on it.

`pbt.tsv` is written by [`tests/contracts/table.py`](../../tests/contracts/table.py),
whose help says what to do after a trusted contract has changed.

## Annotations

[trust-annotations.tsv](../../docs/porting/trust-annotations.tsv) has the
judgements of people. A key consists of the file, the function, the kind and a
digest of the place, so it does not change when lines move. The second column is
the digest of the whole function. If either no longer fits, the tool stops,
because the judgement has to be made again: read the place, then write the new
key and digest from `--keys`, or delete the line, which leaves the place to the
machine. Every stale line is listed at once. A line for `component:NAME` gives
the external input of a component.

## Limits

- Types are not inferred. A pointer that comes from a call, a field or a pattern
  is often unknown, and then the class is too. The origin of a pointer is
  followed within one function and in the order of the text.
- Names are resolved by their last parts and the imports of the file, within
  its units. If several definitions fit, only what all of them have in common
  is used: one without `requires` makes the place `partly`.
- `class` and `external input` of most rows are not reviewed by a person.
- Assembly in `.S` files has a row only through `global_asm!`; the others are
  listed below the counts. A change in a `.S` file does not change a key.

## Independent count

`crosscheck.py` compiles every unit with the lint `unsafe_code` of rustc and
compares places, not only numbers. The group `verify` of `tools/aarch64/check.sh` runs it:

```sh
tools/ledger/ledger.py --json ROWS
tools/ledger/crosscheck.py ROWS VERUS aarch64 FOUND
```

No place differed, for unsafe blocks, functions, implementations, extern blocks
and `global_asm!`: on aarch64 with the crates of `0627587` (125 compilations of
122 units), and on x86-64 with those of `17ea3fc` (141 of 138 units, rustc under
Rosetta).
