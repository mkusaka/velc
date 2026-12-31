# Independent contracts for more scanner paths

Add a manual scope for three Prusti checks and one Aeneas/Lean check. The
routine checks are unchanged. The prover inputs are outside the release
build and are compared with the shipped Rust before proving any contract.

| Scope | Contract | Wrong version |
| --- | --- | --- |
| `decimal-small` | C11 `strtod` and musl `decfloat`: on acceptance, a maximal plain decimal run of one to eight bytes gives its exact integer value, at most 2^24. An absent or nondecimal first byte is rejected. | Admit 2^24+1. |
| `scanf-set` | POSIX `fwscanf` and musl `vfwscanf`: save the optional inversion and first member position, and find the first eligible closing bracket before NUL. A bracket in the first member position is not a closer. | Close with a caret instead. |
| `catalogue` | musl `catgets`: any hit is a complete, aligned entry of the requested unsigned key; string lookup finds the first NUL or proves no such NUL exists in the supplied suffix. | Compare with a different key; return the initial string cursor. |
| `tz-lean-number` | musl `getint`: consume the maximal ASCII decimal prefix and compute its value modulo 2^32, for all slices and starting cursors. | Accumulate in radix 9. |

The scanf cursor is a model of a readable wide string, not a pointer proof.
The TZ Lean proof models core's `RangeInclusive::contains` using its two
comparison operations and runs with only Lean's standard axioms. The scanf
closer and catalogue's no-terminator case are explicit beyond Verus's
contracts. The stage does not prove every decimal token, scanf directive,
catalogue lookup, or TZ field. Neither a model nor a solver is a release
input.

Provisional proof steps took 64 s, 41 s, 101 s and 173 s (52880585952,
52882120617, 52868826348, 52881871589 respectively). Run these longer checks
by hand or on scanner-stage branches. Revisit pointer and full scanner
contracts after the safe models and the borrowing front ends support them.
