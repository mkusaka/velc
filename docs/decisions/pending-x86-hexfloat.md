# Use the musl hexadecimal sequence on x86-64

**Trial; not yet adopted**

**Tried.** On the previous pin, retaining 17 nibbles saved 280 B per
scanner but left short `strtold` at 1.878/1.820 times musl (53185472690).
The small exact-normal shortcut still took 1.452/1.407 times musl
(53185804424). A second dyadic cut for binary32/64 added 544 B per scanner
and left long `strtod` at 2.879/2.857 times musl (53185923575). Skipping a
sticky suffix beat musl on long `strtold` (0.788/0.572) but slowed wide long
decimal in the alternate layout (1.104 times base; A/A 0.990; 53186287072).
An exact PC64 shortcut still missed short and boundary (53186637203).

**Tested replacement.** Use one bounded reader for the first eight digits,
nine fractional digits, sticky, exponent and consumed position. Perform
the fractional recurrence, normalization, bias, `scalbnl` and destination
store in musl's order at the caller's x87 precision and rounding mode.
Remove the default multiword hex division path and the width-specific hex
stage. Keep decimal and the separate exact-IEEE build on their own routes.

**Benefit.** The first literal trial matched 8,640,000 native observations
across all modes and PC24/53/64 (53188182259). In the paired grid, all
wide entries met the speed gate, and both scanner links shrank 940 B
(53188824375). Short narrow `strtod` took 0.768/0.773 times musl. Returning
ST0 directly from the same stage (53189496899) saved 1,036/1,020 B per
scanner and 2,449 B in `strtold` in the default layout. Its repeat search
matched 8,640,000 observations (53189604696); Verus checked 383 functions
and refused four changed lexical helpers (53189602413, 53189728595).
A native reversed subtraction returned the wrong sign (53190115650).

**Drawback.** The same grid missed every narrow `strtold` cohort,
25/23 narrow binary32/64 cohorts and the direct `strtod` size limit
(+1,104/+1,120 B). The direct-ST0 trial still took 1.750/1.735 times
musl on short `strtold`, and direct `strtod` grew 1,040/1,056 B.
The final inline reader repeated 8,640,000 matches (53191132164), but
reduced short `strtold` only to 1.162/1.169 times musl, still missing
51/50 of its 64 frequent cases (53190240248).
Narrow binary32/64 text met the size cap (+1,008/+1,024 B), wide text
missed it (+1,280/+1,296 B), and decimal timing moved outside A/A.
The integer proofs no longer establish the default hex division cut;
the decimal quotient proof remains live. The lexical proof and the
native x87 premise must not be described as a universal result proof.

**Arm control.** AArch64 stays unchanged. The binary128 M27 nearest
result is correctly rounded by velc; musl treats the discarded suffix as
an exact half in the affected class. For M105 velc sets the required C
`ERANGE` on nearest overflow; IEEE 754 does not specify `errno`. A scratch
binary128-only policy change (53189796325) matched those rows with +128 B
per scanner and long-double text link, 0.926/0.925 times base on the narrow
boundary and small changes on the other cohorts. That sampled result is
not universal parity and gives no reason to change the Arm policy here.

**Decision.** Do not land on the strength of differential agreement or
a reduction in scanner size alone. Revisit only with a passing paired grid,
decimal controls, rare cases, both native targets and the required ABI,
proof, effect and wrong-version checks on one candidate.
