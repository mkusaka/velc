# Trial: isolate and profile the bottom-up heap proof

The pin is Verus `0.2026.12.27.fb52791` (MIT). Usage below is in the library
sources, not in the bundled vstd. The reference is the guide under
`source/docs/guide/src` at `fb5279106582f89d3b3124a4650f55c31780443c`.

| Feature | Current use | Candidate and limit |
|---|---|---|
| Auto spec | No `when_used_as_spec` in library sources | Use an exec-derived spec for simple decisions like `velc-sort`'s `left`; it can remove duplicated arithmetic, not raw-pointer trust. |
| Broadcast groups | Used, e.g. raw-pointer and layout groups in `velc-ldso/src/memory.rs` | Narrow the arithmetic facts visible to conversion proofs in `velc-strtod`; only change scope if a profile shows unrelated instantiations. |
| Opaque specs | Used for sorting predicates in `velc-sort/src/lib.rs` | Keep the heap's permutation facts local if they dominate a profile; opacity needs explicit reveals and removes no axioms itself. |
| `spinoff_prover` | No annotation in library sources | Isolate `velc-sort`'s `bottom_up` (already has `rlimit(50)`) so the solver sees fewer unrelated facts and can run it in parallel. Extra contexts can cost more. |
| `integer_ring` | Not used | Could shorten polynomial identities in calendar arithmetic; it needs Singular and does not discharge inequalities, overflow or memory safety. |
| `bit_vector` | Used, e.g. exponent and range classification in `velc-math/src/exp.rs` | Could separate register-width arithmetic in the scanner and copy-window proofs; it cannot justify reading extra bytes or decode a raw instruction. |
| `compute` | Used in `velc-strtod`, `velc-stdio`, `velc-avl`, and `velc-termios` | Prefer for fixed tables and constants; it does not certify a runtime loop or arbitrary input bounds. |
| Triggers and profiling | Explicit triggers are used, e.g. in `velc-sort`; no routine library profile gate | Measure `bottom_up` with `--profile-all` before tuning triggers. The instantiation cost is a heuristic, not a proof. |
| AIR seed stability | No library seed test | Replay the same heap obligations at Z3 `smt.random_seed` values 0, 7 and 42. This samples seeds, not correctness or every seed. |

Try spinoff and seed/profile diagnostics first because they require no new
trusted body or dependency and do not change any specification. The harness
also tries a false postcondition in the isolated proof and compares the whole
core objects with and without the ghost annotation. Neither the candidate
attribute nor the wrong version is in library source.

Native results pending; no change to the release proof configuration proposed.
