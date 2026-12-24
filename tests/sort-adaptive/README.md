# Budgeted adaptive qsort and qsort_r

The existing sorted/descending detector now reports the length of the detected ordered prefix. For an ascending prefix of at least eight, the sort repairs the remaining elements by adjacent exchanges. If the first sample stops early, an ascending eight-element middle sample may select the repair too, but then it starts from a one-element prefix: the sample alone never permits skipping unsorted data. A single budget of floor(n/8)+8 exchanges applies to the entire repair. Exhaustion reuses the verified heapsort on the whole current permutation, without allocating. For n≤12 insertion sort is unchanged; for 13–23 only the heap path is used.

Verus checks the actual executable prefix direction, sampled range when successful, insertion budget/decrement, ordered prefix after every completed insertion, and whole-array ordering/permutation for success and fallback. Raw comparator consistency and the physical representation/exchange of distinct, valid C objects retain the pre-existing FFI trust boundaries. No stability or full memory-model proof is claimed.

The required fixture checks complete record identity for both callback signatures, including deliberately unaligned arrays, a nearly ordered array with a difficult beginning, 65 small inversions and heavy displacements forcing fallback. Success is not based on elapsed time. The independent untouched libc-test qsort driver remains in the required original-functions suite.

Optional warm benchmark on this x86-64 AMD EPYC 9V74 machine, pinned musl 1.2.6, glibc 2.41. Thirteen shuffled interleaved rounds per case on each of two CPUs; timings are median microseconds per entire sort. A/A is a byte copy of the baseline executable. One GCC-built C object per comparison links to all four native providers. All outputs pass byte-by-byte records and identical digest checks.

| Workload | CPU | Before / A/A | Repair | musl | glibc |
|---|---:|---:|---:|---:|---:|
| 8,192 × 4 bytes, one swapped adjacent pair | 4 | 1569 / 1654 | 59 | 463 | 704 |
| same workload | 6 | 1412 / 1476 | 56 | 396 | 654 |
| 8,192 × 4 bytes, 16 separated adjacent swaps | 4 | 1525 / 1609 | 85 | 612 | 724 |
| same workload | 6 | 1433 / 1460 | 65 | 431 | 658 |
| 1,024 × 32 bytes, 65 adjacent swaps, qsort_r | 4 | 133 / 136 | 8.7 | 55 | 64 |
| same workload | 6 | 132 / 130 | 7.9 | 60 | 61 |
| 1,024 × 32 bytes, fully shuffled, qsort_r | 4 | 128 / 127 | 133 | 723 | 123 |
| same workload | 6 | 129 / 128 | 122 | 798 | 121 |

The clear win is for sparse disorder, not all distributions. Fully random results vary, and no universal libc speed ranking is implied. CSVs store elapsed time, comparison count and checksum for every run. An earlier fixed 64-exchange prototype lost its benefit immediately after 64 moves and was not selected. Use bench.sh with actual pre-change and current native release directories to repeat; BENCH_CPU_INDEX selects an index into the process's allowed CPU set.
