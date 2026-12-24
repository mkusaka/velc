# Stock bzip2 1.0.8: offline S31 application benchmark

The source manifest pins the original bzip2 Unix sources and license plus the
stock sample files retained in the reference archive. The benchmark does not
edit upstream sources and only runs the actual bzip2 executable, using
generated file streams in a private scratch directory. It compares S31 static
velc with identical A/A relinks, pinned musl 1.2.6 using the same native SDK C
objects, and glibc 2.41 using the corresponding sources and compiler flags
with its own libc headers. All executables are static and undefined-free.

    python3 run.py --core /path/to/checked/target/velc \
        --sdk /path/to/velc/tools/velc-cc --musl /path/to/pinned/musl \
        --source /path/to/bzip2-1.0.8 --cpu 7 > evidence.jsonl

A 2+ MiB structured corpus and 1.7 MB mixed deterministic corpus are generated
from the checked Python source. Independent Python bz2 codestreams produce
expected SHA-256 values and decode to each exact original corpus. All timed
and RSS child outputs must match exact expected SHA-256 bytes. This checker
is independent of measured executables, but not an independent proof of the
bzip2 algorithm (Python bz2 uses libbz2). The compressed input for each
decompression is fixed. Temporary corpus files and ELF artifacts are removed
after replay; no network, shell interpretation of user inputs, or system files.

Nine seeded interleaved rounds time compression and decompression separately
at bzip2 level 9 on one selected CPU. Wall and CPU time include process
launch and file stream I/O. Reported throughput uses uncompressed corpus bytes
over the measured operation wall time. A separate wait4 supervisor measures
peak RSS in three other interleaved runs; its benchmark child has a private
timeout. Be mindful of the shared VM and A/A noise; the measurements do not
guarantee ordering in other applications or workloads.

## Captured S31 result

Provider order in this section is velc A, identical velc B, pinned musl and glibc.
Wall / CPU medians (milliseconds):

- Structured compression: 348.46/337.84, 376.26/350.59, 335.92/331.85, 352.72/347.07.
- Structured decompression: 80.23/71.69, 91.76/67.77, 71.35/70.97, 79.23/69.55.
- Mixed compression: 187.17/180.34, 173.16/172.26, 169.42/168.49, 172.77/171.67.
- Mixed decompression: 138.61/138.09, 93.86/93.41, 101.05/100.51, 103.42/103.07.

There were 144 measured processes plus 48 independent RSS processes, all
matching the expected output. The identical A/A executable paired wall ratios
have quartile intervals containing 1 (as broad as 0.54–1.53). VM's sampled
one-minute load changed from 5.40 to 6.79 while workers were pinned to CPU7.
No reliable provider ordering was distinguishable on this capture. Full
sample-level measurements and identities are kept in evidence.jsonl
(SHA-256 5ab5e83adba94011e19bd6471aa3013e1cce7dce0ba9ef46d8651bea288e90f7).
