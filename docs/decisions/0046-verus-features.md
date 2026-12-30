# 0046: Trial: isolate and profile the bottom-up heap proof

**2026-12-31 · Trial not adopted**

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
trusted body or dependency and do not change any specification. The trial
also tries a false postcondition in the isolated proof and compares the whole
core objects with and without the ghost annotation. Neither the candidate
attribute nor the wrong version is in library source.

Run 52857317417 checked both CPU profiles (four Verus workers). On x86-64 the
whole core verified 750 units in 9.11 s without and 8.88 s with spinoff;
`bottom_up` used 8.61M vs. 20.24M Z3 resource units. On AArch64 the whole core
verified 720 units in 35.46 s vs. 31.98 s; `bottom_up` used 46.86M vs. 10.72M.
The core object hashes were unchanged on both CPUs. All six focused
verifications per CPU (with and without spinoff at seeds 0, 7 and 42) passed,
and the false postcondition
was refused. Profiling at seed 0 recorded 6,286 vs. 8,792 user-level
instantiations on x86-64 and 6,287 vs. 6,322 on AArch64. The total trial took
81.0 s and 269.5 s, respectively, including the normal import setup.

The script of the trial is not in the tree: it is at `1f8c1a7d` as
`verification/verus-feature-trial.py`, and before it is used again it has to
refuse a run whose profile is missing or did not parse. Do not ship the spinoff annotation: a single whole-core time pair
per CPU cannot establish a stable gain, and x86-64 more than doubled the
prover work for the target proof, and an earlier x86-64 pair went the other
way (10.69 s without, 11.15 s with). Revisit with a repeatable speedup across
architectures and seeds, or a proof that otherwise times out. None of the
other candidates removes a named trusted body by itself.

Evidence: 52856647060 first measured the x86-64 objects and exposed a harness
mistake in reading the focused JSON report; 52857317417 ran the fixed trial at
`6ea132578a4da01cb7663c2cc4f412222b0ad6f9655416492d6e0f8622ac8701`.