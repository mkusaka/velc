# Cached getline/getdelim comparison

Run on Linux x86-64, with baseline and candidate velc core outputs, the exact
musl installation, a GCC using the desired glibc sysroot (native in the
recorded run), and an available logical CPU:

```bash
bash benches/getdelim/run.sh BASELINE_CORE CANDIDATE_CORE MUSL_PREFIX gcc CPU fresh.jsonl
```

Requires Bash, Python 3, binutils, coreutils, taskset, a compiler and pinned
musl-gcc. Optional `ROUNDS=1` runs a quick correctness/replay sanity pass;
use the default nine rounds for the full 135 case/round rows. Output path
must not already exist. The script hashes the single common C object and
reference/runtime archives; it does not build any velc runtime.

The source is compiled once with the glibc compiler's public C11 headers
(`-std=c11 -O2 -fno-builtin`, `_GNU_SOURCE` requested for POSIX stdio
declarations). The common object uses only ordinary matching C/POSIX
ABI symbols. Only glibc gets that compiler's default startup/link flags;
musl receives the same object via pinned musl-gcc with `-static`; both
velc static ET_EXECs link the specified artifacts directly with ld.
A/A makes a second independent old link and checks byte identity.
The exact same object drove all five owners in the recorded run.

Each child fills an exclusively-owned temporary file with deterministic
bytes, verifies complete records and the final EOF/cursor, and times 15
warm passes over 1 MiB using CLOCK_PROCESS_CPUTIME_ID. Mode 0 is getline
with newline, mode 1 getdelim with 0xff, mode 2 getdelim without occurrence
of newline. These fixed workloads do not assert every high-byte delimiter
alignment in the pinned reference. Each row is
`[round, nominal_record_bytes, mode, {owner: [cpu_ns, semantic_digest]}]`.
Runs shuffle shapes and owner order with seed 37037. The record
digest must agree, and each process separately compares every byte during
its first untimed-for-reporting pass. This measures a physically buffered
stdio workload, not disk hardware throughput or an all-stdio speed claim.

Recorded fixture run: AMD EPYC 9V74 80-Core VM / Linux 6.18.64 x86-64,
logical CPU 4; Debian GCC 14.2.0-19, glibc 2.41, musl 1.2.6 source
9fa28ece75d8a2191de7c5bb53bed224c5947417. Velc baseline
7ade3bcfae78aa16782af567258b4128360071dd release artifact, candidate
the same archive with only stdio.o replaced by the checked cached-line
source. Timings are not portable; environment interference is reflected
in the A/A control. `rounds.jsonl` is the original 135-row raw run,
not the output of a reconstruction; `summary.txt` is the original
five-ownership median summary.

Original SHA-256 identities:

- Common C object: c1ef89694b23617f14736bd6a2de1b45e5787d190a73c511c447ee5a230b7a87
- Raw rounds: 7d15f0997579affe6a5980bd007bd9655d4a0e61033bd2de7d1cf1bd8da3e1ad
- Baseline and A/A executables: 804aed7dc8791f31391eb326a6e5f7a6051e68b232273b31a05fce29904ee360
- Candidate executable: 12ce15e07f7eca02b423d450bf4380f35b6fd8da233c2e45ced853da8e085d1f
- Pinned musl executable: fa7f75183fb9925aa2ae5bf0889b1dad6af82b8a48c47bb5fa55747085699635
- glibc executable: d4c18631723465e61d2031f17be2e1831aaaa0318bf8d9b9b2e356b1962dd73f
