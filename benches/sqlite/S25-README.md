# SQLite 3.50.4 in-memory workload, S22 before / S25 after
Use Linux x86_64 and pinned offline SQLite amalgamation/musl 1.2.6. For comparable timings, quiesce competing work on a CPU in the current process affinity set. This benchmark selects the lowest allowed CPU and interleaves five providers in randomized order each round with a fixed seed, recording both CPU seconds and wall time. Old A and B are identical ELFs replayed twice. All velc and musl ELFs use the same pinned C objects; glibc 2.41 uses the same sources and flags, separately compiled with its own headers. The independently computed digest is f572b9d5fb1764a1 for every run.

    python3 rerun-s25.py --core /old/core --candidate /new/core \
        --ready /new/sqlite-candidate-ready --musl /musl/prefix \
        --sqlite /sqlite/amalgamation > comparison.jsonl

The nonempty readiness marker must be written separately by the build owner after independently validating the frozen candidate. Its hash, the provider archive and ELF hashes and C objects are in the resulting JSONL. Scratch objects are removed after the run. Wall-clock measurements include launch overhead; the RSS numbers are a separately supervised diagnostic (Linux wait4 reports peak resident KiB, not allocator accounting). No results are inferred outside this workload, machine, object pair and chosen provider builds.

The marker's first whitespace-delimited field is the lowercase SHA-256 of the candidate static archive (compatible with sha256sum). Optional --allocdiag runs after timing and RSS, and is valid only for the exact velc providers with the reviewed 24-byte allocation header; its larger diagnostic memory use is not part of benchmark RSS. Its rows record externally successful allocator returns, not raw mmap syscall counts. Both providers must report zero dropped events.

Captured result: all 75 workload invocations matched the digest. Median wall/CPU seconds: old A 2.733/2.585, old B 2.633/2.591, new 0.396/0.388, musl 0.305/0.304, and glibc 0.281/0.281. CPU MAD was 0.249/0.244/0.061/0.046/0.043 seconds in that order. Both old arms were slower in every round than the new arm. Musl was variable (CPU IQR 0.264–0.883 sec); no ordering is generalized past this sampled workload. Independently supervised peak RSS medians: 467568/467564/26000/13924/13684 KiB. The captured output is s25-evidence.jsonl, SHA-256 07dfacfb7b39e0ada0765790b44cd925b22d9dbfba3d6b858ea84af8f8b9a036.

Frozen result: 75/75 independent checksums matched. CPU medians in seconds
(old A/A, new, musl, glibc) 2.585/2.591, 0.388, 0.304, 0.281; wall medians
2.733/2.633, 0.396, 0.305, 0.281. Different round ordering or machine load
can change these numbers materially. The reported 6.67x is a ratio of
medians of old and new CPU time for this workload. The musl/glibc medians
were faster than the candidate. The separate three-probe median child peak
RSS was 467568/467564 KiB old, 26000 KiB new, 13924 KiB musl and
13684 KiB glibc. This is child high-water RSS, not malloc/live-set bytes.
The S25 benchmark binary used the S22 production archive with only the
actual verified allocator member replaced. Native source gating is separate.

The optional allocation diagnostic was run separately after the above timings
(recorded in s25-allocation.jsonl). Both runs reported the independent digest
and zero dropped events. External successful allocation returns routed to
individual mappings dropped from 210,850 to 3,043, exactly the already-direct
requests above 4,096 bytes. Pooled returns rose from 112,614 to 320,421. The
old 32- and 40-byte requests accounted for 94,471 and 113,336 direct returns
respectively; they were all pooled in the new run. These are not kernel
syscall counts; the diagnostic reads only the two reviewed velc headers at
live allocations. The glibc and musl runs do not introspect allocator layout.
