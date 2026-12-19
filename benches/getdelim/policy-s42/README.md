# S42 default vs named getdelim-musl126 profile

Frozen source b66c970, actual complete S42 artifacts. Reproduction from
that checkout (substitute the absolute pinned-musl installation):

    ROUNDS=9 bash benches/getdelim/run.sh target/velc target/getdelim-musl126 MUSL_PREFIX gcc 4 fresh.jsonl

An unchanged original C input was compiled once (source SHA256 cd5a73a88cf94ae50cbef876d185e5b13f99b9d499ffe66e87e4b7487f1c8c81;
object SHA256 c1ef89694b23617f14736bd6a2de1b45e5787d190a73c511c447ee5a230b7a87).
The original runner separately links both S42 default control executables
and admits them only if byte-identical, then links the named policy and
pinned musl/glibc. No changed source, capacity, toolchain or profile
artifacts were assembled. Artifact checksums and machine facts are in
toolchain.txt and provenance.txt. Native timings are ET_EXEC; no performance
conclusion is asserted for PIE, although both input artifact directories
were complete builds.

All 135 randomized CPU4 paired rows had the same semantic digest across
all five executables, and each executable validates every output byte
on its own first pass. High-byte rows are ONLY for the fixed 0xff record
placements in this fixture, where the policies are semantically comparable;
other layouts can differ by the deliberately selected policy. Mode 0 is
ASCII newline (getline delegates to getdelim); mode 1 is comparable 0xff;
mode 2 is one ASCII-delimiter-absent 1 MiB record and its five nominal
length labels do not imply different input shapes. These runs only
characterize CPU time for these fixed private files, not all I/O.
