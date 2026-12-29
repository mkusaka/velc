# Migration evidence · 30 December 2026

- Step 57 failed before the Arm math comparison because velc_c.o now included unrelated thread entries. `tests/aarch64/math/compare.py` discards unused sections for both probes and still checks the provider of every symbol.
- Signal masks, waits, assertion handling, dispositions and jump buffers moved. All five worker revisions verified on both CPUs. The eight sample sizes held across those five moves. Use full `unit::harness` names for bounded checks (52539461538). Prepare `make rust-std-target` first (52549983745).
- Ten math units moved. Both-target verify 52515397794 and x86 suites 52515343120 passed. Keep direct hot entries and isolated constants. The x86 split avoided 648–784 bytes of growth. Symbol audit 52519377922 matched baseline 52520929087, still incomplete at 1654/1666 static and 1648/1650 dynamic. The evaluator truncated the report.
- Base took the entry macros and shared heap rights. velc-contract is retired. Comparison 52487028235 found byte-identical objects at each of four transitions (142 x86 and 123 Arm). The merged math entries use velc_base::defined.
- The proof map resolves module and receiver names, retaining ambiguous candidates and sibling macro uses. On the combined tree 74 safety, 43 result and 67 termination entries per CPU have Verus proofs. Arm has 265 additional complete Kani result checks. Changes in attribution alone add no proofs. See `docs/porting/proof-summary.md` for current results. Keep the 1,657-name denominator per target.
- Historical syscall survey at `c3651beb` counted 277 operations and 86 instruction sites. Recheck against current owners before consolidating kernel assumptions. Historical unused-file lists also need revalidation before deletion.

## Measurements worth retaining

- Static size still exceeds musl. In `tests/archive/sizes.json`, limit is a ceiling. Step 57 worker measurements for the thread example (text/data bytes) went from 27628/536 to 27692/552 Arm and 16400/600 to 16448/616 x86. Empty, mutex and output stayed flat. Inspect GOT accesses and optional hooks before speed work.
- Three allocator BSS trials saved about 59 KB per malloc program but all slowed allocation. Even the table variant took 13.078–13.297 versus 12.459–12.665 ns per x86 100-byte pair. Revisit only with new measurements.
- Prior samples, rerun before optimizing. For 1,000-byte fputs the time ratio to musl was 2.25 on Neoverse V2 and 2.71 on Xeon 6975P. Check bytewise length scans. On Xeon 8573C key create/delete took 394/422/23 ns and eight-thread setuid 88469/92474/35679 ns in velc/musl/glibc order. glibc is a speed reference only.
- Reference only — `work/archive-{proto-crates,pcell-prototype,rows-wip,regex-prefilter}`. Failed backreference searches can be quadratic. The prefilter added 4,119 bytes and slowed compilation 1.5–2×. It lacks a guard for self-referencing groups. Keep it out of main.
