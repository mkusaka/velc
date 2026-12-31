# Scalar real-arithmetic math certificates

Run from a velc checkout containing the native binary32 kernels:

```sh
python3 /path/to/powf-real.py crates/velc-math/src/float32/powf.rs
python3 /path/to/tanf-real.py crates/velc-math/src/trig32/tanf.rs
```

The checkers parse the executable constants and enforce the expected operation grouping. They use only Python's standard library and exact rational interval arithmetic. Printed decimals are explanatory approximations; the admission inequalities are exact.

* powf: uniform absolute error below 2.871e-11 of the real base-2 logarithm approximant over all 16 reduced representation cells; real exponential polynomial error below 1.039e-10 on ±1/64 and 7.324e-9 on ±1/32.
* tanf: uniform absolute error below 2.866e-8 of the real tangent ratio polynomial over |x| ≤ π/4 + 2^-48 (analytic limit used at zero). Lower bounding cosine and bounding the polynomial numerator with exact midpoint and derivative intervals avoids spurious cancellation width.

The binary64 certificates (`kernel-*.py`, `cosh_input.py`, `lanczos-real.py`) take their sources through `sources.py`, which has the one table of reviewed hashes. After a change to such a source, review every certificate that names it, then renew its row; `python3 sources.py` checks all rows at once and runs at the start of `tools/build.sh`.

These do not claim refinement of IEEE floating execution, computed range reduction, flags/traps, final table-scale or reciprocal rounding, or universal correctly rounded results. Strict native evidence remains separate.
