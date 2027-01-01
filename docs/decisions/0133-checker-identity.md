# 0133: Keep checker evidence attached to its source

**2027-01-01 · Adopted, in part corrected by 0134**

[The follow-up](0134-checker-scope.md) withdraws the unsafe shortcuts and
supersedes the Arm `mbsnrtowcs` termination upgrade and the four digest edits.

The proof map now resolves the free function of a directly declared module
before considering a homonym in the calling file. It takes only the live
branch of simple target `cfg!` conditionals, including a false target on
the left of a simple conjunction. It does not infer general Rust conditions.
`verification/proof_map.py --test` checks the two `wide16` calls and the graph
of a target choice. Ambiguous method receivers still keep all candidates.

The AArch64 rows changed relative to the same inputs at the base:

| Entry | Change |
|---|---|
| `mbsnrtowcs` | Termination goes from partial to by form, with already-verified loops in `decode`, `run` and `widen_part`. `run` calls the vector helpers, not the other driver that reaches `Text::slice`. Safety still partial, without that false trusted edge; I16 still applies. |
| `strcspn`, `strpbrk` | By form unchanged; the x86-only `find_first` loop is not reached. |
| `strsep`, `strtok`, `strtok_r` | By form unchanged; remove the x86-only `find_first` loop and its U3 outside that path. I14 and I16 remain. |
| `wcschr`, `wcsrchr` | By form unchanged; no x86-only `forward` loop. |
| `wcslen` | By form unchanged; no x86-only `forward` loop. |

No x86-64 row or result verdict changes. No runtime code, proof premise,
trusted body, or reviewed pin changed.

The contract table keeps explicit module qualification and import aliases
when resolving spec dependencies. Four digests drop unrelated homonyms:
`image` and `image_with` use `memory::place`, not `Relocation::place`;
`Input::number` uses `arguments::fits`; `hand_over` uses `owner::owns`.
Check assignments remain unchanged. Duplicate contract keys and duplicate
check names on the same CPU now fail; disjoint CPU definitions still work.
`tests/contracts/test_table.py` exercises the collision and both duplicates.
The inter-unit contract gate checks the build coverage and multiplicity of
each `defined!` item, not merely its existence in one file. Archive definitions
are counted as rows, not deduplicated by the member label from `nm`. `--wrong`
requires both a duplicate invocation and a repeated member label to fail.

Mutant diagnostics must name the edited source path and line, not a file
with the same basename. `verification/mutants.py --test` swaps the file while
leaving the line and diagnostic intact. `verification/static.py --test`
checks that a misspelled source unit no longer inspects nothing successfully
and that the non-C caller exception does not follow a name into another file.

Remaining limits: unresolved contract receiver types and re-exports retain
conservative name lookup. Check assignment text is a file-level sanity check,
not a proof that the selected check exercises the contract through its helpers.
Proof-map macros and indirect dispatch are not a Rust resolver. Static source
counts for makers and erased rights are tripwires,
not ordered or function-level identities; compare the site ledger and reviewed
source as well. The mutant runner's constant and macro rows intentionally have
wider diagnostic scopes than a single edited function. Revisit these when
there is source-level identity available to replace the respective heuristics.
