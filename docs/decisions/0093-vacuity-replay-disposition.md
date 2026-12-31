# 0093: Use concrete callers when the SMT vacuity replay is inconclusive

**2026-12-31 · Adopted**

The historical AArch64 capture in run 52856091852 covered 203 proof-map
rows. At 500 ms per Z3 query, 37 rows had both feasibility and false-post
refusal under the active SMT axioms; 74 had no reachable returning
countermodel, 28 had no unambiguous explicit return obligation, and one
baseline did not replay as UNSAT. The remaining 63 lacked a precondition
witness. These are not counts of end-to-end C proofs.

Run 52859652174 rechecked exactly the 63 rows with both an existential and a
direct feasibility query. All 63 direct queries returned UNKNOWN: 56
incomplete quantifiers and seven incomplete arithmetic. None returned UNSAT.
The arithmetic rows were `a64l`, `__wctrans_l`, `__wctype_l`, `wctrans`,
`wctrans_l`, `wctype`, and `wctype_l`. The remaining names, by proof unit:

- `dirfd`: `dirfd`, `telldir`; `mntent`: `hasmntopt`; `search`: `insque`, `remque`.
- `spawn`: `posix_spawn_file_actions_init`; `posix_spawnattr_` with suffixes
  `getflags`, `getpgroup`, `getsigdefault`, `getsigmask`, `init`, `setflags`,
  `setpgroup`, `setsigdefault`, `setsigmask`.
- `termios`: `cfgetispeed`, `cfgetospeed`; `thread-meta`: `pthread_getcpuclockid`;
  `thread-sync-extra`: `pthread_barrier_init`; `wait`: `mtx_destroy`.
- `velc-c`: `rand_r`; `pthread_attr_` with suffixes `getdetachstate`,
  `getguardsize`, `getinheritsched`, `getschedparam`, `getschedpolicy`,
  `getscope`, `getstack`, `getstacksize`, `init`, `setdetachstate`,
  `setguardsize`, `setinheritsched`, `setschedparam`, `setschedpolicy`,
  `setstack`, `setstacksize`; `pthread_getattr_default_np`.
- `velc-c`: `pthread_barrierattr_` with suffixes `getpshared`, `init`,
  `setpshared`; `pthread_condattr_` with `getclock`, `getpshared`, `init`,
  `setclock`, `setpshared`; `pthread_mutexattr_` with `getprotocol`,
  `getpshared`, `getrobust`, `gettype`, `init`, `setpshared`, `settype`;
  `pthread_rwlockattr_` with `getpshared`, `init`, `setpshared`.

The direct-caller suites cover these 63 names: 61 Rust bodies and two ELF
locale aliases. The 35 pthread-attribute rows are included in the 41-case
attribute check, and ten spawn rows in the 15-case spawn check. The remaining
16 distinct bodies are in the `strings` and `gaps` caller groups. Thus there
is positive evidence against contradictory requires for the 63, rather than
an assumption that UNKNOWN means SAT. The two aliases do not have contracts
or Rust bodies of their own.

Use `verification/vacuity-smt.py` on demand with the pinned native verifier,
Z3, `--check`, `--capture`, `--arch`, and `UNIT=EMPTY_DIR` for each unit. The
control distinguishes a satisfiable input, contradictory requires, and a
reflexive postcondition. Among 37 confirmed x86-64 rows, the scan flagged none
as reflexive and proved for none that it follows from its precondition
(52857599994). The scan prints the same answer for SAT and for UNKNOWN there,
so only a row with a raw SAT shows that it does not follow. This is not an
exhaustive tautology search. Reject a gate based on this replay: its checks use the
original SMT axioms and only return obligations the parser can locate. For
entries without a result contract, adding a false clause tests refusal, not
whether a meaningful result has been specified. For supported entries, an
isolated wrong result against the original clause tests more than `ensures
false` alone. Revisit generic coverage when Verus exports a stable API for
preconditions, body branches, postconditions, and declaration identity.
