# Distinguish a completed refusal from a diagnostic fragment

**2027-01-01 · Adopted after step 115 review**

The mutant runner now applies inner `cfg` attributes when descending into an
inline module. The dormant-route fixture covers both `#[cfg(test)] mod` and
`mod { #![cfg(test)] ... }` and checks the changed import actually passed to
the compiler. A disabled alias cannot turn a changed dependency into an
unchanged one.

On both isolated and whole-unit paths, a refusal needs a normal nonzero
process exit and no successful verification summary. Proof failures still
need the verifier's failure report; ownership failures can occur before a
report exists. Normalize Z3's `WARNING: ` prefix only for proof diagnostics.
Controls include exit -9 and a success summary paired with an error in both
diagnostic classes, with and without the prefix.

The `float_parts` bounded control still leaves the imaginary sign unchanged;
its anchor now names the actual representation transport expression. The
Verus and Kani runners use one exact-once source-anchor check. The source-only
`python3 verification/mutants.py --test` validates both tables and both native
targets' Verus rows without running either verifier.

The proof map names its existing indirect-call scope as U8 in rows with a
reachable emitted indirect call. This does not identify a pointer target,
copy a callback's possible assumptions into its caller, or restore invented
static edges. A C callback supplied by the program can call any C function;
what it does is outside the static attribution. The summary repeats this
scope. U8 adds no verifier premise or runtime trust.
