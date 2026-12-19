# Matched adaptive sort checkpoint

Use `CPU=2 SAMPLES=7 ./benches/sort.sh target/fresh prior.so`, where the
prior object is the DSO built from d020800. The baseline and upgraded ELF
hashes, host and pinned reference revision are in metadata.txt. The complete
60-workload grid, including regressions, is preserved; higher ns is slower.
No CPU isolation is assumed beyond process affinity in a shared VM. Every
provider is timed on the same machine with identical replicated input and
post-timing sortedness checks. Correctness, pointer metadata and permutation
are separately checked in `make leaves`.

For 8,192 4-byte records, random input took 702 µs vs prior 1,143 µs,
glibc 613 µs and musl 3,977 µs. Ascending took 18 µs vs prior 985 µs,
glibc 209 µs and musl 119 µs. This is an adaptive fast path, not overall
parity. Provider order and runtime noise can affect the measurements.
