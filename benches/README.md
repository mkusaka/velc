# velc memory benchmark

Linux x86_64, GCC-compatible compiler, binutils, Python 3.11+. Baseline setup
assumes a normal glibc host and a separate musl 1.2.6 install with
`bin/musl-gcc` and `lib/libc.so`. Use sources from the official upstream tag
(`9fa28ece75d8a2191de7c5bb53bed224c5947417` in the verified checkout). Omit
`--musl-prefix` and `--musl-source` for a glibc-only run. Omit
`--candidate` if the velc shared ELF is not built. The comparison does not
substitute a fixture for missing velc.

```sh
./verify-harness.sh
./run.py --samples 7 --cache hot --output results-hot \
  --musl-prefix $VELC_REFS/musl-prefix \
  --musl-source $VELC_REFS/musl \
  --candidate ../target/velc/libvelc.so
./run.py --samples 7 --cache rotate --output results-rotate \
  --musl-prefix $VELC_REFS/musl-prefix \
  --musl-source $VELC_REFS/musl \
  --candidate ../target/velc/libvelc.so
```

- Both reference C harnesses use the same source/compiler flags. The musl
  harness is compiled with its own `musl-gcc`, started by the exact reference
  loader, and rejected unless it reports 1.2.6. The glibc host loader selects
  its normal dispatched implementation. The candidate is explicitly loaded by
  its path into a glibc benchmark process.
- Each operation's function pointer must belong to the requested ELF, by
  `dladdr` and device/inode; the resolved ELF and offsets appear in the raw
  logs. A missing symbol, ownership mismatch, and forbidden direct C-runtime
  dependency fail closed. The check is not proof regarding internal calls or
  static linkage. The verification script exercises wrong-owner, missing
  export, and actual dependency-supplied export rejection.
- Calls are indirect through runtime addresses, built with `-fno-builtin`
  and no LTO, with return values consumed. CPU affinity is fixed; process and
  CPU details, loader environment sanitization, compiler/link settings, ELF
  digests/dependencies, and execution order are recorded. Repetitions rotate
  backend order and shuffle cases deterministically.
- 672 cases: lengths 0 to 1MiB with thresholds and four alignment pairs;
  disjoint copy/move/set; both overlap directions at distances of 1 and 32
  where defined; equal, first-different, and last-different comparisons. Hot
  reuses buffers; rotate uses a power-of-two slot ring capped at 8 MiB and
  4096 slots. Rotate is not a guaranteed cache miss; tiny operations necessarily
  have a smaller footprint. Allocation, population and warmup are untimed.
- Per-backend raw CSV has the duration, calls, and CPU for every sample.
  `summary.csv` reports medians and min/max in ns/call and baseline/backend
  median ratios (>1 faster than baseline). Inspect min/max dispersion before
  drawing conclusions. Call/timing overhead is not subtracted. Measurements
  on a cloud VM do not establish a universal CPU threshold or whole-libc
  performance. A proof, ABI audit, and independent differential tests are
  still required; the benchmark does not prove correctness.

For large-copy threshold tuning, add `--suite large --only memcpy` (or
`memmove`, `memset`, `memcmp`; omit `--only` for all operations).
This uses 9 lengths from 128 KiB to 32 MiB with the same alignment/case
generators. The rotating slot allocator defaults to a 64 MiB target in
this suite; override the target via `--rotate-mib` (1–256). A slot has two
buffers; at least one slot is used even if its size exceeds the target.

To measure a tuning change against the original in the same pinned process
schedule, add `--prior-candidate /path/to/prior-velc.so` along with
`--candidate /path/to/new-velc.so`. Both paths must be distinct ELF contents.
The per-key `median_velc_prior_over_backend` value for velc >1 means the new
ELF was faster for that case. Use `python3 diagnose.py results/summary.csv`
for a compact summary; its unweighted case statistics are not a workload mix.

## Sorting

After `make build`, run `./benches/sort.sh` or
`CPU=1 SAMPLES=7 ./benches/sort.sh target/my-sort prior-libvelc.so`.
The optional second argument adds the previous candidate as a matched provider.
The driver pins a CPU, alternates provider order, checks actual candidate
symbol ownership by inode, and launches the musl-linked executable with
the pinned loader. It times identical C callbacks and record layouts, not
inlined Rust sorting. The five distributions include all equal, ordered,
reverse, few-key and random arrays of 12–8,192 records, widths 4 to 64.
Input replication, warm-up and order checks are outside the timed interval.
Values are nanoseconds per complete sort, not per record. Raw samples, medians
and hashes are retained. VM timing is not a cross-CPU performance claim.
