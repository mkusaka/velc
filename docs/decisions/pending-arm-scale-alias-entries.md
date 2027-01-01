# Check the four newly exposed Arm scale entry gaps

**2027-01-01 · Trial**

Verifying the Arm `scalbn` and `scalbnf` callees left four ordinary C
entries as sole blockers: `ldexp`, `ldexpf`, `scalbln`, and `scalblnf`.
Check the existing forwarding path in both crates. `ldexp[f]` passes the
same operands; `scalbln[f]` uses the same signed saturation to `i32`.
Each checked body must reject a wrong exponent. The only executable
assumption is the already recorded Arm H3; the x86-64 paths are unchanged.
This does not establish rounding, flags or traps.

The Arm math probe (`tests/aarch64/math/probe.c`) calls all four entries.
`tests/math-edges/edges.c` calls all four on x86-64. Whole-object comparisons
use `61089ff16b9764250eea4076cffe87aa2a27e7c2b64165086bd10d150e3e469a`.

The first verifier jobs (53136264540 and 53136478059) matched the
`velc_bytes` objects but stopped at the C linker-attribute inventory.
The inventory now names the four new Arm C contracts and their helpers.
The global negative run (53137299799) exposed the corresponding boundary
inventory entry, which now also names the four linker-only attributes.
