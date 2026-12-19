# Native fgets cached-line batching

    ROUNDS=13 bash run.sh BASELINE_CORE CANDIDATE_CORE MUSL_PREFIX gcc CPU fresh.jsonl

The baseline is the recorded frozen release archive and the candidate
changes only its verified stdio.o member. Each uses the same startup;
the C source is compiled once. Old A/A executables are independently linked
and checked byte-identical. The comparative reference links use pinned
musl static and glibc hosted. CPU time includes the loop and invocation.
The fixed workloads use independently owned temporary files, default FILE
buffering, warm rereads and a byte-exact untimed-for-reporting first pass.
They do not measure disk throughput, all applications, or all libc inputs.

Randomized CPU4 run, AMD EPYC 9V74 VM, GCC 14.2.0, GNU ld 2.44,
glibc 2.41 and pinned musl 1.2.6. The test repeats each shape 13 times.
Each row is [round, record_bytes, mode, {owner: [cpu_ns, digest]}].
Mode 0 has newline at the specified record ending and room beyond that
newline (unless the single record fills 1 MiB). Mode 1 puts no newline
in the file and each record fills the available destination budget exactly.
Both modes feed the same logical work to all five implementations. Short
musl no-delimiter records can repeatedly scan beyond the output budget
inside its already valid FILE buffer; no general ratio is inferred.

The tested fixed shapes show robust scoped improvement over the frozen
velc baseline; A/A captures timing noise and the long cases still trail
the reference implementations. Raw times and original source are retained
for independent replay. The candidate only changed the native FILE
cache traversal performed inside fgets; no published ABI name or
optional policy was added.
