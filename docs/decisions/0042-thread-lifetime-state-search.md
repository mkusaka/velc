# 0042: Use Stateright for thread lifetime

**2026-12-31 · Adopted**

## Context

The thread protocol couples several userspace phases with Linux exiting a
specific generation of a task. The model needs explicit, separately typed
states for the creator, worker, disposer and kernel, and an executable
projection for a native replay on an application-provided stack. Using that
stack twice is a case of velc and musl, not a right that POSIX gives.

## Trial

Use Stateright 0.31.0 (MIT), with the registry SHA-256 in `Cargo.lock`.
Its versioned documentation and `Model`/`Checker` examples describe state
fingerprints, `Property`, breadth-first checking and discovery paths.
[`thread-life`](../../verification/protocols/thread-life/README.md) contains
one transition relation, reachable controls, and a deterministic checked
projection for the native test. The only transition that the
early-reap control changes is the one of a waiter that noticed `EXITED`. Its
run checks the safety properties and leaves out the four on reachability.

## Decision

Keep a Rust model for this protocol so that phase and action payloads have
ordinary Rust types and the same `next_state` can check the native replay
schedule. Stateright uses state fingerprints; it does not automatically
extract a transition graph from the shipped Rust, and the test observes only
part of a model trace. The Cargo dependency graph is larger than TLC's runtime
setup. If build cost pushes the check beyond the CI budget, try a cache or
run the larger sweep separately before raising the job limit.

Evidence: the changeset adding this decision contains the model, fixture and
workflow. Run 52852361505 checked 224,645 distinct states (depth 71) and refused
the early unmap in 18.5 s, with a cold toolchain and build.
