# Decisions

Record a trial or a choice between tools in the same change. Use one
`NNNN-short-title.md` per decision, under 60 lines. State what was tried,
what was found, the benefit and drawback, the decision and what would change
it. Cite repository evidence. Mark refusals and failed trials; do not invent
missing reasons or numbers. Link replacements to superseded records and back.

If the integrator has not assigned a number, add the record as
`pending-short-title.md` in the same change and list it in the report for
integration. The integrator assigns `NNNN`, renames the file, updates links,
and adds its single index row. Keep the index in ascending number order,
one row per assigned record; do not reserve numbers or index pending files.

| Date | Decision | State | Summary |
|---|---|---|---|
| 2026-12-31 | [0001 Use several proof tools](0001-use-several-proof-tools.md) | Adopted | Keep independent, overlapping checks and name exactly what each establishes. |
| 2026-12-30 | [0002 Work in vertical slices](0002-work-in-vertical-slices.md) | Adopted | Follow one C path, move only what it needs, and measure both targets. |
| 2026-12-28 | [0003 Move units bottom-up](0003-move-units-bottom-up.md) | Schedule superseded | Keep downward crate boundaries; no migration-first schedule. |
| 2026-12-30 | [0004 Land only the reviewed, tested SHA](0004-land-only-reviewed-tested-sha.md) | Adopted | Require independent review and full evidence on the same commit. |
| 2026-12-30 | [0005 Share fresh CI artifacts](0005-share-fresh-ci-artifacts.md) | Adopted | Build once per full run and start independent checks alongside it. |
| 2026-12-30 | [0006 Route native CI runners](0006-route-native-ci-runners.md) | Adopted | Preserve native defaults and qualify alternate runner classes. |
| 2026-12-31 | [0007 Pin reviewed trust inputs](0007-pin-reviewed-trust-inputs.md) | Adopted | Check the whole inputs and review changes before repinning. |
| 2026-12-30 | [0008 Regenerate tables at integration](0008-regenerate-tables-at-integration.md) | Adopted | Reconcile target rows and regenerate from the combined source. |
| 2026-12-31 | [0009 Make the wrong version fail](0009-make-the-wrong-version-fail.md) | Adopted | Require a passing original and rejection at the intended obligation. |
| 2026-12-30 | [0010 Pin Verus on both targets](0010-pin-verus-on-both-targets.md) | Adopted | Qualify upgrades with object comparisons and controls on both targets. |
| 2026-12-28 | [0011 Keep the view library experimental](0011-keep-view-library-experimental.md) | Refused | Keep the experiment out of shipped proofs; do not assume the RC11 cycle rule. |
| 2026-12-30 | [0012 Match musl and name trust](0012-match-musl-and-name-trust.md) | Adopted | Use pinned musl as the behavioral and performance target and justify extra premises. |
| 2026-12-30 | [0013 Measure both CPUs and layouts](0013-measure-both-cpus-and-layouts.md) | Adopted | Use matched controls before attributing speed or size changes to code. |
| 2026-12-30 | [0014 Allow page-local assembly reads](0014-allow-page-local-assembly-reads.md) | Adopted | Do not infer anything from lanes outside the promised C extent. |
| 2026-12-30 | [0015 Prove raw C entries](0015-prove-raw-c-entries.md) | Adopted | State actual C rights and keep erased cross-unit obligations explicit. |
| 2026-12-26 | [0016 Prove live atomic invariants](0016-prove-live-atomic-invariants.md) | Adopted | Put word permissions and step histories in vstd invariants. |
| 2026-12-27 | [0017 Prove model progress with verus-tla](0017-prove-model-progress-with-verus-tla.md) | Adopted | Reuse executing transitions and state fairness separately. |
| 2026-12-28 | [0018 Check unproved Rust with Kani](0018-check-unproved-rust-with-kani.md) | Adopted | State the AArch64 harness domain; complement Verus without generalizing bounds. |
| 2026-12-26 | [0019 Search memory orders with loom](0019-search-memory-orders-with-loom.md) | Adopted | Search the shipped paths in small modeled schedules, not every execution. |
| 2026-12-30 | [0020 Do not switch to size flags](0020-do-not-switch-to-size-flags.md) | Trial not adopted | Keep release flags until a smaller profile also qualifies on speed and proof. |
| 2026-12-30 | [0021 Use explicit CPU dispatch](0021-use-explicit-cpu-dispatch.md) | Adopted | Keep runtime capability checks and the current non-IFUNC scope. |
| 2026-12-27 | [0022 Keep shipped code panic-free](0022-keep-shipped-code-panic-free.md) | Adopted | Prove the bound and check that no panic dependency survives compilation. |
| 2026-12-30 | [0023 Drop scan variants that cost time](0023-drop-scan-variants-that-cost-time.md) | Adopted with refusals | Keep the x86-64 size reduction; revert the slower combined Arm trial. |
| 2026-12-29 | [0024 Reject the incomplete regex prefilter](0024-reject-regex-prefilter.md) | Refused | The speculative search shortcut grew code and had incomplete semantics. |
| 2026-12-31 | [0025 Share printf conversion work](0025-share-printf-conversion-work.md) | Adopted with refusals | Keep shared work and the measured layout, not every inlining variant. |
| 2026-12-30 | [0026 Bound allocator mapping reuse](0026-bound-allocator-mapping-reuse.md) | Adopted with refusals | Keep bounded reuse and separate probe starts, not the colliding trial. |
| 2026-12-30 | [0027 Put allocator tables in BSS](0027-put-allocator-tables-in-bss.md) | Adopted | Keep the integrated layout; earlier size trials lost allocation speed. |
| By 2026-12-19 | [0028 Bound startup name probes](0028-bound-startup-name-probes.md) | Historical; replaced | The startup-only filter is absent from the current loader. |
| 2026-12-28 | [0029 Check the M8 side condition](0029-check-the-m8-side-condition.md) | Adopted | Prove each thread's obligations without assuming RC11 or proving the hardware. |
| 2026-12-26 | [0030 Reject Vest for DNS](0030-reject-vest-for-dns.md) | Refused | The library did not cover message references or qualify for shipped objects. |
| 2026-12-28 | [0031 Defer PCell lock state](0031-defer-pcell-lock-state.md) | Deferred | A successful proof trial lacked a valid two-compiler object comparison. |
| 2026-12-30 | [0032 Keep proof-map attribution conservative](0032-keep-proof-map-conservative.md) | Adopted with refusal | Do not drop ambiguous possible callees to improve a verdict. |
| 2026-12-31 | [0033 Widen the FILE lock depth](0033-file-lock-depth.md) | Adopted | Keep the 32-bit owner futex; count nested acquisitions in 64 bits. |
| 2026-12-31 | [0034 Check ctype contracts for vacuity](0034-ctype-vacuity.md) | Adopted | Witness each contract and refuse false and empty postconditions on demand. |
| 2026-12-31 | [0035 Keep the pinned verifier for weak-memory views](0035-weak-memory-views.md) | Adopted | Prove ownership against the release write; reconsider upstream when its model covers the targets. |
| 2026-12-31 | [0036 Check a small instruction subset over the bytes](0036-assembly-byte-model.md) | Adopted | Compare the shipped machine code with a model of the few instructions it uses. |
| 2026-12-31 | [0037 Start cross-unit protocol checks with TLC](0037-protocol-model-checkers.md) | Adopted | Model a composition that no single proof covers and replay its schedules. |
| 2026-12-31 | [0038 Keep atomic evidence in one table](0038-atomic-inventory.md) | Adopted | One row per written atomic site, checked against the source. |
| 2026-12-31 | [0039 Prove leaves again with Prusti](0039-independent-rust-provers.md) | Adopted with refusals | Independent contracts for two UTF-8 leaves; other provers did not qualify. |
| 2026-12-31 | [0040 Keep Alive2 for small LLVM-only refinements](0040-alive2-ctype.md) | Adopted | On-demand check of three loop-free AArch64 functions; not MIR or assembly. |
| 2026-12-31 | [0041 Put the owner word of a FILE lock first](0041-file-lock-owner-order.md) | Adopted | Reorder the two words of the lock; orders, depth and the outer FILE layout stay. |
| 2026-12-31 | [0042 Use Stateright for the thread lifetime](0042-thread-lifetime-state-search.md) | Adopted | A typed Rust model of creator, worker, disposer and kernel, whose schedule the native test replays. |
| 2026-12-31 | [0043 Check executable trusted leaves with Kani](0043-kani-trusted-leaves.md) | Adopted | Ten bodies that Verus assumes, over bounded inputs on both CPUs, with named wrong bodies. |
| 2026-12-31 | [0044 Check the buffer and copy assumptions of stdio](0044-kani-stdio-memory.md) | Adopted | Five byte operations over four-byte objects with every fitting window, and the address of `error_text` with errno and strerror modeled. |
| 2026-12-31 | [0045 Model the comparison masks at the assembly boundary](0045-x86-comparison-masks.md) | Adopted | Kani checks the wrappers over a model that native tests compare with SSE2 and AVX2. |
| 2026-12-31 | [0046 Do not isolate the heap proof with spinoff_prover](0046-verus-features.md) | Trial not adopted | Mixed cost on the two CPUs; lists which newer verifier features are used and which could help. |
| 2026-12-31 | [0047 Try SLEIGH as the decoder of the byte checks](0047-sleigh-decoder-trial.md) | Trial not adopted | It decoded the restorers and `strlen` right, but lifting is not yet a check of a contract; the small SMT models stay the gate. |
| 2026-12-31 | [0048 Bound the roundoff of selected math kernels with Gappa](0048-gappa-kernel-roundoff.md) | Adopted | Seven strict subdomains, on demand; it covers the evaluation of the graph, not approximation or reduction. |
| 2026-12-31 | [0049 Prove progress over shipped synchronization steps](0049-verus-tla-progress.md) | Adopted | Temporal models of `pthread_once` and others use the same step predicates as the code invariants. |
| 2026-12-31 | [0050 Prove aggregate progress of reader-writer locks and the VM gate](0050-reader-writer-and-vm-progress.md) | Adopted | Somebody is admitted under the named fairness; no claim for a single caller. |
| 2026-12-31 | [0051 Check the return of a refused stream with Kani](0051-kani-stream-refuse.md) | Adopted | The shipped body returns −1 for any descriptor and error; the errno slot is modeled. |
| 2026-12-31 | [0052 Keep concrete witnesses for the pthread attribute contracts](0052-pthread-vacuity.md) | Adopted | 41 entries are called with real values that meet their preconditions, and each refuses `ensures false`. |
| 2026-12-31 | [0053 Compose two provers at the packed decoder state](0053-decoder-proof-split.md) | Adopted | Lean proves the pending marker, Prusti the bounds and status of the multibyte decoder. |
| 2026-12-31 | [0054 Check executable ownership projections with Kani](0054-kani-ownership-leaves.md) | Adopted | Eight executable projections of search, alloc and lock, three of them with byte snapshots from before the call. |
| 2026-12-31 | [0055 Compare two loaded-block masks with scalar predicates](0055-loaded-block-masks.md) | Adopted | Z3 finds no difference over all bytes and keys; the instruction lift is by hand. |
| 2026-12-31 | [0056 Check ranked single-thread memory effects with Kani](0056-kani-base-state.md) | Adopted | Five leaves of `velc-base` that read or write one cell; part of the core suite. |
| 2026-12-31 | [0057 Run the pinned Gappa check in the full AArch64 job](0057-gappa-ci.md) | Adopted | About two seconds; a changed kernel source stops the job until its model is read again. |
| 2026-12-31 | [0058 Check TLS spills as disjoint intervals](0058-tlsdesc-frame.md) | Adopted | Register spills of the dynamic TLS resolver as intervals and names, not an SMT array; allocation and helpers are premises. |
| 2026-12-31 | [0059 Check the Arm litmus with upstream herd7](0059-arm-litmus.md) | Adopted | Small Arm programs from the emitted code; a separate job of the full run, about 100 s. |
| 2026-12-31 | [0060 Sample longer schedules with Shuttle](0060-shuttle-orders.md) | Adopted | Random and PCT schedules under sequential consistency beside the weak-memory search of Loom. |
| 2026-12-31 | [0061 Keep the scalar tail of the short line scan](0061-short-line-input.md) | Rejected | An overlap load gains on cold 16-byte lines and loses 2 to 3 ns on lines of 8192 bytes. |
| 2026-12-31 | [0062 Check the phase futex of a barrier, not just the count](0062-barrier-progress.md) | Adopted | On the registered multi-party path, P9 gives publication and the phase wake; P10 gives count drainage after publication. P11 covers the sole destroyer's leaving-queue progress to its first successful zero observation, not general admission, individual waiter return or completion of the shared VM wait. |
| 2026-12-31 | [0063 Do not add GenMC beside Loom, herd7 and Shuttle](0063-genmc.md) | Rejected | It confirms weak CAS and the SeqCst order over LLVM code, but the semaphore model crashes the checker and two condition plans run out of time. |
| 2026-12-31 | [0064 Prove readers of foreign bytes again with Prusti](0064-independent-reader-contracts.md) | Adopted | Independent contracts for DNS fields, formats, exponents and small readers; two routine scopes, the rest by hand or on stage branches. |
| 2026-12-31 | [0065 Hand the right to an allocator class through its lock](0065-allocator-storage-right.md) | Adopted | A typed slot of the signed lock carries the cell right; PCell itself grew an Arm object by eight bytes and stays out. |
| 2026-12-31 | [0066 Check the emitted Arm memcpy by residues](0066-memcpy-residue-model.md) | Adopted | Register arithmetic as integers modulo 2^64: under a second where bit vectors ran out of time; disjoint ranges only, not `memmove`. |
| 2026-12-31 | [0067 Compare scalar wrappers with bytes from before the call](0067-kani-scalar-memory.md) | Adopted | Snapshots of both inputs as the oracle, and controls that change an input; on demand. |
| 2026-12-31 | [0068 Check the wide comparison wrappers over staged ISA models](0068-kani-wide-masks.md) | Adopted | NEON, AVX2 and AVX-512 wrappers in Kani, and the models against native instructions on samples; on demand. |
| 2026-12-31 | [0069 Check the CPU and aligned-byte probes](0069-kani-memory-probes.md) | Adopted | Aligned key and group probes, CPUID and XGETBV wrappers over models; the instructions stay premises; on demand. |
| 2026-12-31 | [0070 Compare stdio leaves with bytes from before the call](0070-kani-stdio-oracles.md) | Adopted | Independent copies as the oracle for copy and lent, and two stream transitions; bounded objects. |
| 2026-12-31 | [0071 Check what the vector calls of stdio forward](0071-kani-stdio-vectors.md) | Adopted | Pointers, lengths, order and replies of read and write vectors over modeled C calls; no kernel I/O. |
| 2026-12-31 | [0072 Check four executable effects of the output sinks](0072-kani-sink-views.md) | Adopted | Window, error flag, start and the errno slot as values; erased rights and TLS stay outside. |
| 2026-12-31 | [0073 Prove that one named wait for a signed lock ends](0073-lock-call-progress.md) | Adopted | Admission of one ticket under stated fairness once others stop taking the lock; not the return of a C call. |
| 2026-12-31 | [0074 State three readers again in Lean](0074-lean-reader-contracts.md) | Adopted | DNS name skipping by grammar, time-zone words by position, decimal counting steps; on demand. |
| 2026-12-31 | [0075 Check the emitted x86-64 memcmp, and what its bit scan leaves behind](0075-x86-memcmp-bit-scan.md) | Adopted | All lengths and first differences over the decoded bytes; the zero-input premise of BSF is named. |
| 2026-12-31 | [0076 Check the mapping calls and bank words of the allocator](0076-kani-allocator-mapping.md) | Adopted | Forwarded operands and results of map, unmap and remap for every errno; no actual mapping, zeroing or copying. |
| 2026-12-31 | [0077 Check five bridges to the thread record and the kernel](0077-kani-base-io.md) | Adopted | Errno word, open and close-on-exec against staged models; no TLS ownership and no real descriptor. |
| 2026-12-31 | [0078 Name the open premise of buffers that something else fills](0078-filled-opaque-asm.md) | Open | Every byte has to be initialized before the slice exists; two callers do not establish it. To be removed with a raw pointer. |
| 2026-12-31 | [0079 Prove that one named wait for the lock of a stream ends](0079-file-lock-progress.md) | Adopted | The ticket of 0073 on the nonrecursive FILE lock, under the same fairness; not the return of flockfile. |
| 2026-12-31 | [0080 Check the x86-64 disjoint copy with word residues](0080-x86-copy-residues.md) | Adopted | Integer residues follow each loaded word to its store; overlapping memmove stays outside the claim. |
| 2026-12-31 | [0081 Check the emitted memcmp of AArch64 by byte kernels](0081-memcmp-byte-kernels.md) | Adopted | Exact equality masks per 128-byte block, then the first unsigned difference. |
| 2026-12-31 | [0082 Preserve the native search test oracles](0082-search-native-oracles.md) | Adopted | Snapshots before the call for matches, key and field, a native check of the slots that zeroed returns, and a local calloc model for zeroed in Kani against a marked array. |
| 2026-12-31 | [0083 Check the three AVL callback bridges natively](0083-avl-callback-oracles.md) | Adopted | Forwarding, counts and answers of compare, visit and reclaim; no ownership. |
| 2026-12-31 | [0084 Check six executable lock projections on the current word contracts](0084-kani-lock-projections.md) | Adopted | One-thread values of the word operations, Locked::new and vm::words; no receipts and no ordering. |
| 2026-12-31 | [0085 Check variadic exec entry adapters at the helper ABI](0085-variadic-abi-adapter.md) | Adopted | Register slots, overflow address and restored stack of execl, execle and execlp; the scan and exec are premises. |
| 2026-12-31 | [0086 Check the emitted stdio variadic frames as ABI cursors](0086-stdio-variadic-frames.md) | Adopted | Saved slots, offsets and overflow pointer of 22 entries and six aliases; the helpers are premises. |
| 2026-12-31 | [0087 Keep the default-domain cell behind the existing gettext lock](0087-textdomain-storage-right.md) | Adopted | A pocket beside the lock word carries the ticket; the ELF import, the copy and the loads stay trusted. |
| 2026-12-31 | [0088 Caller-stack placement for TLS and thread-specific data](0088-caller-stack-tls.md) | Proposed | A prototype without the extra mapping is as fast as musl, but the lifetime of a borrowed record towards the kernel is not established; not enabled. |
| 2026-12-31 | [0089 Progress of a barrier up to its destruction](0089-barrier-destroy-progress.md) | Adopted | Publication and phase wakes under P9; departures and the first admissible zero that destroy reads, not the final drain, under P10 and P11; no return of a C call and no VM wait. |
| 2026-12-31 | [0090 Keep timezone's copy and fill shared](0090-timezone-copy-shared.md) | Refused | A private copy loop makes one static program smaller and the object, libc.so and every program that already has memcpy larger. |
| 2026-12-31 | [0091 Independent contracts for more scanner paths](0091-scanner-reader-contracts.md) | Adopted | Prusti on short decimals, the scanf set and the catalogue; Lean on the TZ number. Run by hand; the wide cursor and the TZ adapter are written by hand. |
| 2026-12-31 | [0092 Prove DNS section traversal and the resumed decoder payload](0092-dns-sections-decoder-state.md) | Adopted | Lean gives the exact end of a DNS section, and that a saved UTF-8 prefix of at most 15 bits comes back; no name pointers, no C entry. |
| 2026-12-31 | [0093 Use concrete callers when the SMT vacuity replay is inconclusive](0093-vacuity-replay-disposition.md) | Adopted | 63 replay rows without a solver witness: concrete callers for 61 Rust bodies, and two ELF aliases without a contract of their own; UNKNOWN is never read as SAT. |
| 2026-12-31 | [0094 Use concrete callers for scalar, stateful and void contracts](0094-caller-contract-families.md) | Adopted | Real vstd permissions in scratch copies of the units; each listed fixture must match its row of the proof map. |
| 2026-12-31 | [0095 Witness the proved spawn attribute and action-list contracts](0095-spawn-vacuity.md) | Adopted | Fourteen attributes and the initializer of the action list; not the rest of spawn, and no evidence about C callers. |
| 2026-12-31 | [0096 Reach the verified x86-64 spin-unlock call with a native witness](0096-spin-unlock-witness.md) | Adopted | A checked wrapper takes the lock and calls the verified unlock, on a free and on a held word. |
| 2026-12-31 | [0097 Attribute scalar locale, wide and legacy aliases to audited Rust bodies](0097-caller-alias-identity.md) | Adopted | ELF symbol identity per member and section; nothing about the instructions. |
| 2026-12-31 | [0098 Count raw cvc5 replies in the pinned Verus build](0098-cvc5-cross-check.md) | Adopted | Another encoding, not the same obligations. No SAT seen; the AArch64 sweep is incomplete because stdio runs out of time. On demand. |
| 2026-12-31 | [0099 Bound five reduced kernel approximants over the reals](0099-kernel-approximation.md) | Adopted | Exact rationals beside the Gappa graphs; reduced domains only. |
| 2026-12-31 | [0100 Compose expm1 and cosh on the direct binary64 branch](0100-cosh-input-bound.md) | Adopted | At most 2^-46 absolute for 2^-26 <= abs(x) <= 1/4, round to nearest. |
| 2026-12-31 | [0101 Bound the real direct Lanczos kernel on the positive unit interval](0101-lanczos-residual.md) | Adopted | The ideal kernel is within 2^-34 of Gamma on [1,2]; no bound of tgamma as a whole. |
| 2026-12-31 | [0102 Reuse the emitted strlen and memset checks instead of a second decoder](0102-portable-strlen-memset.md) | Adopted | Alive2 stays with the LLVM-only ctype functions. |
| 2026-12-31 | [0103 Gate inexpensive drift checks in the jobs that already build their inputs](0103-cross-check-gates.md) | Adopted | Alias identity, Arm masks and the arithmetic companions run in the full CI; the long sweeps stay on demand. |
| 2026-12-31 | [0104 Check the two emitted timer context handoffs at their Rust cutpoints](0104-timer-context-handoff.md) | Adopted | Both tails enter serve with the same timer and stack; that nothing uses the abandoned frames is a premise. |
| 2026-12-31 | [0105 Check the emitted errno and identity syscall leaves](0105-errno-identity-leaves.md) | Adopted | The errno address and six argument-less calls by their bytes; what the kernel answers is assumed. |
| 2026-12-31 | [0106 Check the Arm memmove overlap paths against the initial snapshot](0106-arm-memmove-snapshot.md) | Adopted | All lengths and distances by loop induction over the pinned bytes; no claim about the x86-64 overlap paths. |
| 2026-12-31 | [0107 Check the x86-64 memmove overlap paths against the initial snapshot](0107-x86-memmove-snapshot.md) | Adopted | The three emitted shapes of the four profiles, all lengths and distances by loop induction; the direction flag is a premise. |
| 2026-12-31 | [0108 Keep round histories out of barrier mutation queries](0108-barrier-mutant-margin.md) | Adopted | The adjacent-step quantifier took 85 % of the instantiations; hidden in register and depart, the dearest refusal needs 2.9 of 50 units on x86-64. |
| 2026-12-31 | [0109 Check the process exit and stack-check bytes at the kernel boundary](0109-process-exit-bytes.md) | Adopted | Whole bodies of _Exit and __stack_chk_fail and the private alias; that the kernel ends the process is a premise. |
| 2026-12-31 | [0110 Check all fields of the saved UTF-8 continuation state](0110-decoder-continuation-state.md) | Adopted | A Lean round trip of the packed state over all payloads, lengths and classes of the packer; not the decoder as a whole. |
| 2026-12-31 | [0111 Use the fused subtraction for the Arm log2 table residual](0111-arm-log2-fused-residual.md) | Adopted | The instruction that musl executes there, under the named assumption FP1; at 87.375 the paired ratio to musl goes from 1.08 to 1.04. |
| 2026-12-31 | [0112 Check the non-cancelling I/O bridges at the kernel boundary](0112-plain-io-bytes.md) | Adopted | Whole bodies of the hidden read, write and close bridges, one system call each, for every return word; not the cancellable public entries. |
| 2026-12-31 | [0113 Check the four naked binary128 forwarders](0113-quad-tail-branches.md) | Adopted | ldexpl, nexttowardl, llrintl and llroundl on AArch64 are one branch to the named function; no arithmetic claim. |
| 2026-12-31 | [0114 Attribute calls from executable source](0114-proof-map-executable-calls.md) | Adopted | Proof text supplies no calls and a stated receiver type picks its method; unresolved calls stay wide. |
| 2026-12-31 | [0115 Carry the FILE lock's slot through its owner word](0115-file-word-handoff.md) | Adopted | The free owner word holds the slot at its last write; an acquiring CAS opens it and a release swap publishes it again. The recursive depth is not tied to it. |
| 2026-12-31 | [0116 Check the `_exit` call and seven floating-environment accessors](0116-exit-call-and-fenv.md) | Adopted | Whole bodies of `_exit` and seven fenv accessors on both CPUs, one shared pin and binding check for fixed public entries. |
| 2026-12-31 | [0117 Keep one table of the sources behind the real-math certificates](0117-real-math-source-table.md) | Adopted | One hash for each source, checked at the start of the build in under a second; it replaced 13 copies. |
| 2026-12-31 | [0118 Measure solver margin on demand](0118-mutant-margin-option.md) | Adopted | An optional run prints the solver units of each refusal and fails above half of the limit; it does not change what counts as refused. |
| 2026-12-31 | [0119 Scan for one-byte delimiters by blocks on x86-64](0119-x86-delimiter-scan.md) | Adopted | A small dispatch out of line sends sets of at most one byte to the hidden strchrnul; one-byte sets go from 3.8-6.7 to 0.35-0.45 times musl. |
| 2026-12-31 | [0120 Try second provers on the readers of patterns](0120-pattern-reader-trials.md) | Adopted | Lean covers the whole repeat count loop of regcomp for every input; two Prusti trials are refused with their limits. |
| 2026-12-31 | [0121 Take the lock of the keys at the end of a thread only for a value](0121-thread-end-key-lock.md) | Adopted | An ending thread waited up to 128 times for the key table, so threads piled up while keys were created and deleted, up to EAGAIN from fork. |
| 2026-12-31 | [0122 Clear the sign of the x86-64 coshf argument in an XMM register](0122-x86-coshf-magnitude.md) | Adopted | At 87.375 coshf goes from 15.1 to 9.9 ns, musl 10.3; from 0.99 to 8.5 one of four placements is 1.07 times musl. |
| 2027-01-01 | [0123 Keep the tail of erff and erfcf apart and load its coefficients in pairs](0123-single-error-functions.md) | Adopted | erfcf at 0.5 goes from 10.7 to 8.5 ns on Arm, musl 9.3; large arguments stay up to 1.29 times musl. |
| 2027-01-01 | [0124 Share the scans that strlcat and strcasestr link](0124-string-link-sizes.md) | Adopted | strlcat on AArch64 goes from 912 to 100 bytes above musl; strcasestr stays 400 and 524 bytes above, the price of its linear bound. |
| 2027-01-01 | [0125 Carry owner-word publications through RMWs](0125-reader-writer-release-sequences.md) | Adopted | Reader-writer locks and pthread_once: an acquire sees the last release through a chain of successful RMWs; it does not open protected storage. |
| 2027-01-01 | [0126 Wake a thread at each release of the thread list, and end a thread without the lock of the keys](0126-thread-end-wakeups.md) | Adopted | Ending threads with 8 values no longer pile up (musl 953, before 3000, now 68 on two x86-64 CPUs); one idle x86-64 CPU without values got worse. |
| 2027-01-01 | [0127 Pass the list of a private condition on through its gate](0127-private-gate-receipt.md) | Adopted | The free gate holds the waiter list and node rights at its last write; an owner opens them only with a receipt of that write. |
| 2027-01-01 | [0128 Give a waiter its node back at the store that opens its door](0128-private-door-receipt.md) | Adopted | A waiter gets its node back at the one release store that opens its door, also after an old load. |
| 2027-01-01 | [0129 Take another round at the end of a thread only if a value was set, as musl](0129-thread-end-rounds-by-mark.md) | Adopted | A value that a signal handler sets at the end of a thread gets its destructor as in musl; a thread that set no value reads no slot. |
| 2027-01-01 | [0130 Outline the x86-64 subnormal decimal guard](0130-outline-subnormal-decimal-guard.md) | Adopted | An uncommon test of the decimal conversion moved out of line; 144 bytes less in each x86-64 scan link. |
| 2027-01-01 | [0131 Prove the binary32 and binary64 representation entries](0131-float-representation-entries.md) | Adopted | Ten entries such as fabs and copysign are safe as a whole; four conversions between a float and its bits are trusted. |
| 2027-01-01 | [0132 Prove the selected floating-point decomposition entries](0132-decomposition-entries.md) | Adopted | modf and modff are safe as a whole on both CPUs, frexp, nextafter and logb on x86-64; two register-only SSE bodies are trusted. |
| 2027-01-01 | [0133 Keep checker evidence attached to its source](0133-checker-identity.md) | Adopted, in part corrected by 0134 | The proof map, the contract table and the wrong versions follow a source file to its own module before its name. |
| 2027-01-01 | [0134 Keep ambiguous checker evidence instead of guessing the scope](0134-checker-scope.md) | Adopted | Where a name has more than one meaning, the checks keep every candidate instead of guessing one. |
| 2027-01-01 | [0135 Require the verified parts of the tokenizers by name](0135-tokenizer-anchors.md) | Adopted | The tokenizers name the verified parts that they run, so that taking one out fails the gate. |
| 2027-01-01 | [0136 Share the scalar representation proof at the complex entries](0136-complex-representation-entries.md) | Adopted | conj and cproj are safe as a whole on both CPUs; no new trust. |
| 2027-01-01 | [0137 Keep decomposition evidence at the calls and targets that use it](0137-checker-evidence-by-target.md) | Adopted | A qualified name in a macro is not a C entry, and an assumption counts only on the CPU that has it. |
| 2027-01-01 | [0138 Screen wide substrings by their endpoints on Arm](0138-wide-search-by-last-word.md) | Adopted | Arm wcsstr looks at the last word of each window first; no case of the 160 measured loses to musl. Needles over eight words are still quadratic, unlike musl. |
| 2027-01-01 | [0139 Require ownership to install the initial publication](0139-owned-initial-publication.md) | Adopted | Only the owner of a word can start its history of publications; the verifier refuses a shared borrow. |
| 2027-01-01 | [0140 Index contract checks by CPU](0140-contract-checks-by-cpu.md) | Adopted | A contract counts as run only on the CPU whose check runs it. |
| 2027-01-01 | [0141 Distinguish a completed refusal from a diagnostic fragment](0141-completed-refusals-and-indirect-scope.md) | Adopted | A wrong version counts as refused only if the verifier ended and said no; the proof map marks indirect calls that it does not follow. |
| 2027-01-01 | [0142 Run the same math and imported-contract inputs in the native checks](0142-same-inputs-for-cargo-and-verifier.md) | Adopted | Cargo and the release build use the same float conversions, and a wrong contract is refused at the call that relies on it. |
| 2027-01-01 | [0143 Bind an entry refusal to one comparison and one obligation](0143-one-obligation-per-entry-refusal.md) | Adopted | A wrong entry contract must fail the named obligation of the named symbol; a contract check stands at the top level of its file. |
