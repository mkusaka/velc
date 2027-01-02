# What has actually been compared?

velc is an independent Linux x86-64 libc, not a drop-in libc or a generally faster glibc. Comparing an ELF symbol name, a return value, an observed exception flag and a theorem about a Rust decision answers four different questions. Successful source builds and application results do not remove the raw ABI, kernel, platform, and foreign-callback assumptions.

## Which checkpoint am I looking at?

A released checkpoint's `evidence/reporter-provenance.json` identifies its **fully executed source commit**, separate from later evidence-only changes. `evidence/clean-binary-replay.json` compares independently generated files and proof verdicts for the default, SSE2 and AVX2 targets. In a targeted source archive use `CURRENT-CHECKPOINT.json` instead. Its inherited `evidence/` describes an earlier complete release, not the newer targeted build. A full compatible ABI would require more than equality within the currently declared subset.

## Observed allocator performance

The committed SQLite 3.50.4 benchmark runs an in-memory 160,000-row transaction/index workload, 5,000 indexed probes and 97 groups. The checksum is also computed by a non-SQLite model. Each comparison uses 15 interleaved rounds per arm; the musl and velc static executables use the same SQLite and harness objects, while glibc uses its own headers. The old A/A arms have identical executable bytes. Peak RSS was observed in separate child processes, not inferred from allocated sizes.

| CPU medians, seconds; smaller is better | Old A/A | Candidate | musl 1.2.6 | glibc 2.41 |
| --- | ---: | ---: | ---: | ---: |
| S22 to S25, tiny allocation capacity | 2.585 / 2.591 | 0.388 | 0.304 | 0.281 |
| S25 to S26, bounded direct-map reuse | 0.428 / 0.421 | 0.421 | 0.459 | 0.374 |

The first change eliminated 207,807 direct-mapped returns at two small sizes, reducing peak RSS from about 467,568 KiB to 26,000 KiB (musl 13,924; glibc 13,684). These are **successful allocation return routes**, not syscall counts. The second change helped a separate medium-allocation turnover microbenchmark, not the complete SQLite workload beyond A/A variation. It may hold three idle mappings with a combined 96 KiB virtual size. Changing ranks between runs are not evidence of universal parity. See `benches/sqlite/{s25-evidence,s25-allocation,s26-evidence}.jsonl` and `benches/medium-map/` for inputs and observations.

The separate stock SQLite thread fixture in `benches/sqlite-threads/` starts each owned worker with its own independent in-memory database. On an 11-round four-worker comparison, the two identical S27 arms took 123/114 ms median elapsed vs musl 115 ms and glibc 84 ms. The A/A spread overlapped musl; this is not a threaded performance win. A 96 MiB *virtual-address* preflight was unsuitable for the glibc comparison and is preserved separately, not mixed into the measurements. Peak resident footprints in the final runs were below 15 MiB.

For a reproducible list of remaining ABI **names**, run `make abi-roadmap` after building the pinned musl reference. It checks every archived object by byte hash against the reference build tree, checks both static archive hashes against the ELF audit, and groups missing names by actual reference source family. Names shared across ambiguous categories are not guessed. This is not an estimate of implementation effort or blanket behavior coverage.

## What does the BusyBox 115 count mean?

At targeted checkpoint 17c63c6 the pinned original BusyBox 115-applet profile executed **110 applets directly in 129 fixture cases**. The remaining five executed separately with bounded substitutes for particular operating-system interactions:

* `id` and `whoami`: synthetic identity and account datasets; no real user records.
* `nproc`: synthetic affinity/topology. The exact 115 profile disables long options; matching an additional profile is not evidence that the original enabled them.
* `timeout`: a real private child and SIGTERM expiry with a pidfd-only signal adapter, not a general numeric-PID kill test.
* `watch`: a genuine bounded two-frame display loop with an allowlisted shell-free worker adapter; neither interactive terminal behavior nor arbitrary shell execution was tested.

This is not 115 unrestricted passes or a claim of equivalence for all arguments, environments or schedules. The original Lua, SQLite, zlib, bzip2, GNU Make and Rust application fixtures likewise have explicit scope.

## Do Alpine's own binaries run?

[tests/apps/alpine](../tests/apps/alpine/compare.py) takes the Alpine 3.25.1 root filesystem and packages, pinned by checksum, and runs each case of [cases.sh](../tests/apps/alpine/cases.sh) in two roots that differ in one file: Alpine's `ld-musl-<arch>.so.1` (musl 1.2.6-r9, with Alpine's patches) and velc's `libc.so` from the quick build (x86-64) or the `library` group of `tools/aarch64/check.sh` (AArch64). In these runs both files had the same SHA-256 as the `libc.so` of a full CI build of the same crates. Output, error text, status and a large slowdown (over three times and 0.5 s) count. A case is run twice on musl so that unstable output is not blamed on velc. A third root with unpatched musl 1.2.6 is consulted only for a differing case. On 2027-01-03 all 21 cases agreed on both CPUs; with `/bin/true` in the place of velc the selected cases differed.

| Programs (Alpine package versions) | Cases | x86-64 | AArch64 |
| --- | ---: | --- | --- |
| BusyBox 1.38.0 `sh` and applets | 5 | same | same |
| musl-utils (`iconv`, `getent`, `ldd`) | 1 | same | same |
| apk-tools 3.0, offline | 3 | same | same |
| coreutils 9.11 | 3 | same | same |
| bash 5.3.9 | 2 | same | same |
| grep 3.12, sed 4.10, gawk 5.3.2, findutils 4.11.0 | 4 | same | same |
| tar 1.35, xz 5.8.5, zstd 1.6.0 | 3 | same | same |

This is what these commands did, not that the programs work with all their options. Python, Perl, Ruby, databases, servers, OpenSSL, git, Node.js, GCC and a load soak have not been run. It runs weekly and on request ([alpine.yml](../.github/workflows/alpine.yml)), not in the landing run.

## Repeating the checks

Use the repository's pinned reference and toolchain setup, then `make check applications`. Do not substitute a cached prior output for a missing current result. Preserve a negative verifier failure separately from a test that fails to compile, times out, or runs out of disk. The current Rust and ELF assumptions, unsupported APIs, locale restrictions and remaining performance losses apply even when all selected gates are green.


### Reference-empty Ethernet ABI entries

On pinned musl 1.2.6 (`9fa28ece75d8a2191de7c5bb53bed224c5947417`),
`src/network/ether.c` (SHA-256
`31d1549189d1b1aebd88565ff9e7683e6074c4d6960f4a78f261d8e2ef0d0384`)
defines `ether_line`, `ether_ntohost` and `ether_hostton` as unconditional
`return -1` functions. The x86-64 archive bodies consist of
`b8 ff ff ff ff c3` (move -1 to the return register, then return).
Velc exports the same three failure-only dispositions; they do not access
arguments, change errno, or write output storage. These names are not
working line parsers or host database lookups, and are not counted as
proved functionality. The parity gate uses only valid in-memory synthetic
arguments; it does not open any configuration file or use the network.

### Reference-empty utmp and utmpx ABI

The sixteen pinned musl 1.2.6 utmp(x) entry points are ABI dispositions.
The iterator functions return NULL, the void functions do nothing, and both
name-selection aliases return -1 with ENOTSUP. They do not open, read, or
write record databases. Velc preserves those dispositions, the SDK record
layouts, and the pinned seven strong/weak pairs and shared weak names.
The ledger labels the entries unverified; these are not working record
storage or queries. The native gate uses only memory-resident synthetic
records and a label that is never opened.

Upstream musl commit `9fa28ece75d8a2191de7c5bb53bed224c5947417`:
`src/legacy/utmpx.c` SHA-256
`3138ac427b05fc86177bf80e5e62a3b84b5d1e14daba1e6b935edc3b9839ce56`;
`include/utmp.h` SHA-256
`4efac28368f7a32374de846c266e2444c864ae548746aa581f50db1f56f9ea8a`;
`include/utmpx.h` SHA-256
`20f84b9fad1c60fbbd81eda0088ceae7acf014d3e9d29c067d5b9209c05e59df`.
See `crates/velc-accounts/LICENSE-UTMP-MUSL`.

### Cooperative cancellation at blocking join entry

`pthread_join` and `pthread_timedjoin_np` check the current thread's
enabled pending request before reading or claiming the target. `thrd_join`
uses that same blocking wrapper. This adds no delivery during a wait,
or public request or cancellation-type API. A ready `pthread_tryjoin_np`
checks pending cancellation after its readiness check and before claiming
the target. The live-target `EBUSY` path still leaves a request pending.

The gate posts requests only to a private fixture worker, before opening
its entry gate. The target is held live, then joined by the fixture's
main thread after cancellation. For the completed-target case, the
fixture first confirms kernel thread exit with a bounded signal-0 query
restricted to the fixture's process and the target's own published TID.
The static and static-PIE tests use the
private ticket; pinned musl tests use its own pthread_cancel. The owned
DSO and same PIE under pinned musl run only the no-request controls.

### Linux capability snapshot ABI

The native x86-64 `capget` symbol implements the read-only query in
musl 1.2.6 `src/linux/cap.c` (SHA-256 `eaa0dc469a7b1e203f213dfb1ec5116e69b52911f23fd226e96c4c839e138c53`). There is no new
SDK declaration or capability setter. The test runs in disposable
processes, queries only PID 0 (self), exercises header version
negotiation and error/canary semantics, and emits neither identity
nor capability values. The kernel owns pointer and write semantics.

### Release of word vector results

`wordfree` releases caller-owned word allocations at
`we_offs .. we_offs + we_wordc`, then the owned vector, and clears only
`we_wordv` and `we_wordc`. A null vector is an immediate no-op.
This follows pinned musl 1.2.6 `src/misc/wordexp.c` (SHA-256 `018c97c999cb60966a0376b71f2c8c187179ef31cf5ddde47b959e8f440e08f8`).
The SDK exposes the LP64 record, its constants, and `wordfree` only:
it does not declare or implement word expansion. Tests allocate their
own vectors and never invoke a shell. The proof covers executable index
and release decisions; raw ownership and allocator effects are native-tested.
