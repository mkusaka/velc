# Selected single-word wide search
Offline, one exact C fixture object for all static providers. This is
one process-local calling-loop measurement, not a workload or general
libc claim. Private ordinary readable buffers are pre-touched. All calls
validate the exact expected pointer before counting an independent
index digest. No profiling settings or other workers are modified.
The call loop also includes a volatile function pointer load and result
check; ns/call includes that common cost.

Reproduce with Python 3.11+, Linux x86-64, offline pinned musl prefix,
GNU ld, and glibc 2.41 compiler. Supply the untouched S46 native core
(identical wide source to pre-improvement S47) for old, the first
verified search patch without distinct entries for fast, and the final
distinct entries for split. No runtime compilation or network.
The runner builds only scratch static fixture ELFs, pins its own
process/children, and refuses to overwrite evidence.

    python3 benches/wcsstr-single/run.py --old OLD_NATIVE_DIR --fast FAST_NATIVE_DIR \
      --split FINAL_NATIVE_DIR --musl MUSL_PREFIX --cpu 7 --output NEW.jsonl

Final matrix: 15 seeded interleaved rounds, 450 timed executions,
same old A/A binary, VM 1-minute load 4.77 to 4.71. Exact source/object,
library, binary hashes, call digest, wall/CPU and per-case MAD/IQR
are in evidence.jsonl. Fixture C object is shared even by the glibc
arm (x86-64 wchar_t and time type ABI asserted, no provider struct
instances or private interfaces used). Glibc uses its normal static
driver, while direct velc/musl links are audited by exact object paths.

| Shape | Old A | Old B | Fast only | Final split | musl | glibc |
|---|---:|---:|---:|---:|---:|---:|
| 15 words, one-word hit index 3 | 9.54 | 9.57 | 2.86 | 3.06 | 4.15 | 14.62 |
| 32,768 words, one-word hit index 1 | 10360 | 10502 | 2.23 | 2.49 | 3.30 | 14.43 |
| 32,768 words, one-word absent | 29572 | 29402 | 9674 | 10927 | 9999 | 33097 |
| 512 words, three-word hit at 400 | 398.64 | 407.91 | 404.20 | 429.29 | 156.55 | 416.50 |
| 512 words, three-word absent | 488.49 | 472.92 | 477.34 | 504.30 | 185.39 | 504.70 |

Median thread CPU ns/call. The large early improvement is removal of
an entire input-width pass, not a general speedup. For long absence,
final vs fast-only matched median is 1.12 with IQR 0.986–1.19, so a
small layout cost is possible, although both are far faster than old.
The multiword controls remain slower than musl; both final/fast paired
IQRs include unity (late 0.842–1.122, absent 0.986–1.104). Shared VM
noise and the static binary/layout differences do not establish a
causal ranking for those modest changes. An earlier exploratory variant
with two wrappers tail-calling a separate body was not selected after
a noisier multiword late-hit increase; the final wcsstr contains the
one actual body, and wcswcs tail-calls it without code duplication.
