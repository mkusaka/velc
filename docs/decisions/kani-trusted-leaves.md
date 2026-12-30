# Check executable Verus assumptions with Kani

## Context

Verus assumes the contracts of trusted bodies. A second tool should execute
those bodies on concrete memory and check each observable postcondition.

## Trial and choice

Use the repository's Kani 0.69.0 and pinned vstd, on native Linux AArch64
and x86-64. Kani is dual-licensed under Apache-2.0 or MIT; neither tool is
shipped. Check the release SHA-256 for each architecture.

Compile a private copy of the exact crate sources with the harness mounted as
a child module. This reaches private leaves without reaching into shipped
objects or changing a reviewed declaration. Compare the full Verus requires
and ensures with the text used for each executable projection, and reject
changed postconditions and deliberately wrong implementations independently.
Ghost permission creation itself is not checked by Kani.

Start with the byte read, environment slot read, auxiliary-vector presence
and pair reads, and the shared raw slice constructor. The byte and vector
extents are at most four elements; by-value inputs are symbolic. The
AT_NULL payload is not initialized. Kani checks pointer safety and enables
experimental uninitialized-memory checks. A compile error or unwinding
failure is not accepted as a successful wrong-version control.

## What would change the choice

Function contracts are useful when a verified stub replaces a slow call;
these leaves do not need one, and stubbing the target would not check it.
Loop contracts can remove an unwind bound, not make a four-element test
cover unallocated objects. Revisit them for leaves whose loops dominate.

## Evidence

Local clause comparison matched five contracts and rejected five changed
postconditions. Native run results and costs are pending.
