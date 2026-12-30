# 0048: Keep Gappa's selected binary64 roundoff bounds on demand

**2026-12-31 · Adopted**

Bit-for-bit comparison against musl can miss an error shared by both libraries.
We translated selected arithmetic graphs from the shipped Rust into Gappa 1.4.1
(CeCILL 2.1; used as a separate tool). On Ubuntu 24.04 AArch64, run
`python3 verification/real-math/kernel-roundoff.py --out SCRATCH`. It downloads
`gappa_1.4.1-1_arm64.deb`, checks the package SHA-256, extracts into a fresh
directory and runs that binary by its explicit path. It needs `curl`,
`dpkg-deb`, and the package's normal shared libraries; it does not install Gappa
or run a copy from PATH. The script checks the source file hashes and reads
exact binary64 coefficients. No tool output is linked into the library.

The error is `rounded evaluation - exact real evaluation of the same graph`.
Each rounded primitive uses binary64 round-to-nearest, ties-to-even. The intervals
are real input intervals; they include all binary64 values in them.
The domains are selected, not claims of full dispatch coverage. Inputs
are direct inputs (`erf` and the two trig kernels) or already reduced arguments
and named intermediate values.

| Selected graph | Input domain | Absolute evaluation error |
|---|---|---:|
| `log2`, AArch64 near-one polynomial and compensated sum | reduced `r` in [−2⁻⁶, 2⁻⁶] | ≤ 2⁻⁴⁵ |
| `erf`, tiny branch | `x` in [−2⁻³⁰, 2⁻³⁰] | ≤ 2⁻⁷⁸ |
| `cosh`, small-branch combination | `expm1` result in [0, 1] | ≤ 2⁻⁴⁷ |
| `tgamma`, direct Lanczos rational only | absolute input in [1, 2] | ≤ 2⁻²¹ |
| `exp`, correction polynomial without the table tail | reduced `r` in [−2⁻⁸, 2⁻⁸] | ≤ 2⁻⁵⁴ |
| `sincos`, direct sine and zero-tail cosine | each reduced argument in [−½, ½] | ≤ 2⁻⁴⁶ each |

On AArch64 the supported command took 2.196 seconds including the tool fetch,
verification and extraction (run 52859215538); the earlier preinstalled run
took 1.847 seconds (52857077304). For each graph the negative
control asks for error in [1, 2] at the lower endpoint and must be rejected
without an iteration-limit error. The first trial hit such a limit in its
control. The final trial requires a complete theorem from Gappa's Coq backend
for each positive bound; it does not run Coq to independently check it.

Keep as a cheap on-demand companion to the existing oracle comparisons. Do
not use it to claim an end-to-end error bound, a ULP result, or correct rounding:
model transcription, range reduction, approximation error, tables outside the
selected graph, other rounding modes, instruction semantics and flags are out
of scope. A complete end-to-end claim would need independently justified bounds
for those pieces and a proof connecting them to the runtime paths.

Do not copy CORE-MATH `.wc` lists into this trial. At `e0a3599597503f2af90311c82e2ca92dc06c789a`
the inspected data files had no clear dataset license, and some incorporate
third-party testlibm collections. A license on an implementation does not
establish permission to reuse the corresponding data collection. Revisit if
upstream identifies the data license. No worst-case list is needed for proving
the interval roundoff bounds above.

Evidence: failures 52852451302 and 52856091415; first passing run 52857077304;
self-pinning command in passing run 52859215538 at
`88d59447053ba0a7869a6c7c0031a254daf76116087db7802ccbf6306a0ebe87`.
A corrupt-package control under Python `-O` refused before extract or execute.
