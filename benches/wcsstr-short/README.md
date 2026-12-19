# S50 short-wide-substring microbenchmark

    ROUNDS=13 bash run.sh BASELINE_CORE CANONICAL_CANDIDATE_VELC_O MUSL_PREFIX gcc CPU fresh.jsonl

S49 baseline 864f421204dee6fb33f99d81229eaf24270555e8; only the whole
FFI velc.o member is replaced in the private candidate archive. The
recorded run uses a byte-identical ordinary Rust/Verus candidate built
with the canonical S49 core flags (including target-cpu=x86-64 and
force-unwind-tables=no). CPU4 pinned, AMD EPYC 9V74 VM, GCC 14.2, GNU
ld 2.44, musl 1.2.6, glibc 2.41. Baseline A/A links independently and
must be byte-identical. All five executables reuse the same C object.
Static velc and musl calls are compared with ordinary hosted glibc links;
numbers include the call and loop, not just implementation latency.

A volatile function pointer enforces a real lookup per iteration.
An independent earliest-window oracle chooses the exact pointer, and
every call in the timed loop is compared against it. Results agree
in all owners. CPU time is normalized by measured calls. For tiny
early-hit cases the candidate does not read the unused haystack suffix.

| Shape | Haystack / needle words | Match geometry |
|---|---|---|
| 0 | 32 / 2 | immediate |
| 1 | 8192 / 3 | immediate |
| 2 | 32 / 3 | absent, sparse |
| 3 | 8192 / 3 | absent, sparse |
| 4 | 8192 / 4 | late, sparse |
| 5 | 8192 / 4 | late, overlap-heavy |
| 6 | 8192 / 8 | absent, overlap-heavy |
| 7 | 8192 / 16 | outside fast scope, late overlapping |
| 8 | 8192 / 1 | S48 character-fast-path control |
| 9 | 16 / 8 | late short overlapping |

Each JSONL row is [trial,shape,{owner:[CPU ns,call_count,expected_offset]}].
The report shows medians ns/call and paired candidate/A/A percentage
quartiles. These are fixed-case measurements; they do not establish a
general substring bound or superiority to libc across all workloads.
