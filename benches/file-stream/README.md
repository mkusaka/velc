# Per-byte versus block FILE throughput

On Linux x86-64, build both velc versions, create an empty result directory, then
run `bash benches/file-stream/run.sh OLD_RELEASE NEW_RELEASE OUTPUT_DIRECTORY`.
All five statically linked ELF files contain the same fixture object. Host
glibc is used only for one independent benchmark executable. A second copy
of the candidate ELF provides a null control: it measures run-to-run noise,
not the overhead of a different implementation.

The runner rotates all arms over eleven rounds on one allowed CPU. For each
512 KiB regular-file case it checks the entire resulting byte sequence and a
checksum before accepting process CPU time, and records both raw observations
and provenance. Inputs are local; filesystem caches are not flushed.
Benchmarks do not claim timings for terminals, concurrent I/O, large working
sets, cold storage, arbitrary processors, or libc as a whole.

One measured AMD EPYC 9V74 run, 512 KiB: fgetc 151.25 to 5.63 ms (musl 1.61, glibc 1.76); fputc 142.91 to 6.70 ms (musl 2.60, glibc 2.65). See [raw paired observations](sample/raw.tsv) and [artifact identities and block-I/O controls](sample/report.json). This was a large reduction in unnecessary locking overhead, not parity with either reference.
