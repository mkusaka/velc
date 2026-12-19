# SQLite 3.50.4 private pthread scaling fixture

One process with either one or four actual worker threads creates a separate
in-memory database per worker, then each inserts 24,000 rows in eight transactions,
builds an index, performs 1,000 indexed lookups and checks a grouped aggregate.
The same independent Python oracle checks every worker's digest. No worker opens
or shares a disk database. SQLite uses its normal threading configuration and
the process uses a barrier before the workers enter SQLite. Threads have a fixed
512 KiB stack request; the benchmark caps its own virtual address-space limit to 512 MiB for equivalent provider arena reservations. Physical RSS is separately hard-checked below 96 MiB.
Process wall/CPU times include startup, creation, teardown and output. Reported
row throughput is the row count divided by full workload elapsed time, not
standalone INSERT throughput.

    python3 run.py --core /frozen/velc/target/velc --musl /pinned/musl/prefix \
        --sqlite /pinned/sqlite-amalgamation-3500400 --cpus 5,6,7,8 > evidence.jsonl

Choose four available nonzero CPU IDs and hold other timing work off them. The
one-worker runs inherit just the first CPU, and the four-worker runs inherit
all four; the kernel may migrate workers within that set. CPU topology and VM
isolation should not be inferred. Scratch output is temporary and the harness
refuses less than 1.3 GB free workspace. It uses pinned source and common
musl-header SQLite/app objects for both velc A/A and musl. The optional
--sqlite-object argument accepts only the exact already-pinned common SQLite ELF
object hash. The glibc arm uses its own C headers with the same source/options.
Eleven randomized interleaved rounds and identical velc A/A expose run noise.
Peak RSS is from separate private wait4 executions with a worker timeout, not
from cumulative child accounting and not part of timing samples. No results
generalize to other SQLite workloads, libc functions or concurrency shapes.

## Captured S27 result

- S27 static archive SHA-256 2e54af708d2284189437deb1fca8c282ac3b6e9e1bc10c4c99df5169a491dfff; checked reference musl 1.2.6, glibc 2.41.
- 88 timed processes and 220 checked worker digests (eecdd7a4e2984c45); another 24 wait4 RSS processes.
- Median wall/CPU in milliseconds at 1T, 4T: velc A 33.76/32.57, 123.40/230.92; identical velc B 25.51/25.07, 114.05/191.78; musl 37.61/37.20, 114.60/233.39; glibc 27.89/23.69, 83.84/142.22.
- Corresponding 1T→4T full-workload rows/sec: A 711k→778k, B 941k→842k, musl 638k→838k, glibc 861k→1,145k. A/A medians differ enough to avoid claiming an S27 throughput scaling win or a reliable advantage over musl. Four-worker velc-A/glibc matched-round median wall ratio was 1.428, IQR 1.243–1.639, on this run only.
- Peak RSS median 4T KiB: 13,132 A, 13,760 B, 7,308 musl, 9,160 glibc. All measured process peaks were under 15 MiB.
- Earlier 96 MiB **virtual address space** attempt aborted on the glibc 4T arm and was discarded rather than counted. The uniform 512 MiB virtual budget does not imply a measured physical RSS of that size.
- Captured raw evidence SHA-256 966fbe29587f746479c87b5fdd0c14437d8e4174a283bbdbdc751e7696ab8c9a.
