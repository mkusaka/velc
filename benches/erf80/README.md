# S58 binary80 erfl/erfcl scoped benchmark

    bash build.sh S58_DEFAULT_RUNTIME PINNED_MUSL_PREFIX
    python3 run.py >summary.txt

Linux x86-64 CPU 7, default round-to-nearest, process CPU time. Absolute
input exponent bands [-24,-2] (small), [-1,1] (transition) and [3,6]
(tail), canonical signed binary80, 4096 deterministic cases per band.
Each run uses 32 passes; there are 17 shuffled rounds, 102 workload
rows and 408 processes. Native A/A runs the same byte-identical binary
twice. All three artifacts are static links of a single frozen C object
and the identified completed S58 native archive, pinned musl 1.2.6 and
host glibc 2.41, with no unresolved symbols or runtime interpreter.
Volatile function pointers and a per-pass memory barrier retain all
calls and result stores. Per-process digests are checked against
untimed raw results; they agree exactly between native and musl.
Glibc is separately validated, not required to agree bit-for-bit.
Before timing, an independent 100-digit mpmath 1.3.0 diagnostic
compares the actual result with a high-precision value for 128 cases per band/function (768 inputs,
each across providers; maximum observed local encoding errors in
validation.json). Scope is sampled round-to-nearest numeric outputs;
no full-domain accuracy or FPSR conclusion, no historical velc
speedup claim (the APIs did not previously exist).

Within-round median time ratios show erfl lower than pinned musl by
38% small, 17% transition, 56% tail. erfcl is 36% lower on small
inputs; transition and tail are indistinguishable at A/A noise.
Against glibc velc is slower in all measured bands; erfcl tail is the
largest gap, about 2.83x median paired time. See inclusive quartiles
and individual rounds. This does not extrapolate outside the fixture.
