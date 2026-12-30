# Try a symbolic cross-check of fork safety

## Context

An explicit TLC search checks the fork model and finds replay witnesses.
Apalache uses a different checker and can run on the same action relation,
without depending on the native replay fixture as a safety oracle.

## Trial

Pin Apalache 0.56.1 (Apache-2.0) and its versioned release tarball SHA-256.
Its versioned running and configuration docs describe `check`, `--length`,
constant initialization, and disabling deadlock checking. Use the fork
module's two safety invariants for a bound of 48 `Next` steps and the
forward-prepare control for four steps, requiring exit 12, a violated
invariant and a machine-readable counterexample. The separate TLC run
retains the progress and deadlock checks and both original controls.

## Decision pending measurement

If this fits the five-minute job with TLC and Stateright, keep it there as a
bounded cross-check. Otherwise keep the working command for manual use and
record the CI budget limit. The 130 MB download is larger than TLC's JAR and
neither solver's acceptance establishes source refinement. A state invariant
check through 48 steps is not a claim about infinite executions.

Evidence: `verification/protocols/apalache.sh` records the pin and exact
commands. Action timings and checker output are pending.
