# 0099: Bound five reduced kernel approximants over the reals

**2026-12-31 · Adopted**

The Gappa check bounds roundoff relative to an exact operation graph, not
approximation error. Run the exact-rational checker next to it when auditing
how selected reduced kernels approximate their reference functions:
`python3 -O verification/real-math/kernel-approximation.py`. It uses Python's
standard library and the same source pins and dyadic coefficients. It refuses
a changed Gappa graph or a narrower roundoff domain.

For every point of each symmetric interval, subtract a truncated reference
series and bound each signed coefficient difference by its absolute maximum.
Bound the remaining log and exp terms by the first omitted absolute term
and a geometric series; the alternating sine, cosine and integrated-erf
series need only the first omitted term. The log2 coefficient scale uses
`ln(2) = 2 atanh(1/3)` with a positive tail enclosure. The erf scale encloses
`2/sqrt(pi)` using Machin's identity, alternating arctangent bounds and integer
square root. These analytic identities and the algebraic simplification of
the reviewed ideal operation graphs are premises of the checker.

All bounds are absolute, measured against real functions of the reduced input:

| Ideal DAG | Reference and input radius | Analytic error |
|---|---|---|
| ARM log2 near one | log2(1+x), 2^-6 | <= 2^-65 |
| Tiny erf | erf(x), 2^-30 | <= 2^-86 |
| Tail-free exp correction | exp(x)-1, 2^-8 | <= 2^-56 |
| Direct sine | sin(x), 1/2 | <= 2^-48 |
| Zero-tail cosine | cos(x), 1/2 | <= 2^-52 |

At each positive endpoint the computed rational lower bound exceeds the
wrong claim of 2^-100. This is a counterexample to each wrong uniform claim,
not merely a failure to prove it. Add the separate Gappa bound by the triangle
inequality to cover IEEE evaluation of each DAG.

Do not infer a bound on complete libm entries, reduction, table scaling,
other rounding modes, flags, or musl agreement. The cosh combine's exact
formula is an identity given exact nonnegative `expm1`. If both the exact and
supplied `expm1` belong to [0,1] and differ by at most delta, the combine's
secant gain is at most 3/8, giving total error at most 2^-47 + 3*delta/8.
The deliberately smaller gain 1/4 is false at the pair (1,1/2). The local
run under Python `-O` took 0.078 s for the six bounds and their controls.
Run 52867673146 repeated these checks in 0.053 s on x86-64 and 0.168 s
on AArch64.

Keep as a companion to Gappa; the proofs need no new CI machine or package.
Separately, AArch64 run 52867113023 ran all seven Gappa controls and compared
all six public functions against pinned musl 1.2.6. All 309,936 sampled calls
agreed in result bits, stored results and flags across four rounding modes;
the musl comparison took 4.245 s excluding the build. This is not a proof.
The Lanczos rational evaluation bound alone does not bound its approximation
to gamma. Revisit with an independently verified Lanczos residual and with
input-error or range-reduction bounds that compose through complete dispatch.
