# 0216: Share musl's hexadecimal sequence on x86-64

**2027-01-01 · Adopted**

**Decision.** Use one bounded reader and musl 1.2.6's ordered x87 stage for
binary32/64/80 text and scanner items. `strtold` and `wcstold` receive ST0
directly and publish the end pointer after the native stage. Keep the exact-IEEE
build and AArch64 policy. Keep the wide compact decimal front ahead of the
hex probe. The rational fallback shares the sign/space cursor, skips
irrelevant keyword probes, and bounds its digit loop by source length.

**Rejected trials.** A 17-nibble prefix, small exact normal and PC64
shortcuts left a short `strtold` gap (53185472690, 53185804424, 53186637203).
A separate dyadic cut grew scanner links by 544 B (53185923575); skipping
sticky nibbles regressed wide decimal (53186287072). An immediate prefix
probe raised wide links by 1,360/1,376 B above the 1,300 B cap (53202323484);
separate decimal digit decoding regressed multiple rows (53205819386).
Postmerge decimal repeats rejected the old wide dispatch (53208966888,
53209707574), then narrow and wide binary80 outliers remained in separate
layouts (53210454383, 53212675679, 53212676047). Keep the slow wide path
separate and remove the narrow wrapper's unconditional spill and jump.
A further move of the wide status handling was not needed and is not shipped.

**Native measurements.** Same-machine interleaved LAND 125, candidate,
musl and identical base A/A, with quartiles and two layouts. All 504 hex
cohorts/layout improved (53213471373); median ratios to base were
0.231/0.234 for frequent shapes and 0.473/0.485 for named rare shapes.
Short narrow `strtold` was 0.466/0.450 of base, 1.241/1.216 of musl. Decimal short and long rows were within A/A in the grid and the 64-round
repeat (53213471357); all 20 scanner/static cohorts/layout were within A/A
(53213620822). GNU text bytes, default/alternate: `fscanf` and `sscanf`
−932/−932 each; narrow `strtof`/`strtod` +936/+952, wide +496/+504;
`strtold` −2,305/−2,279, `wcstold` −2,733/−2,736. Do not add layouts.

**Proof boundary.** Preserve bounded digit, exponent, position and operand
checks. Default hex no longer has its rational exact-quotient, integer
binary80 window-cut, or masked range-guard proof; decimal and explicit
exact-IEEE retain their existing claims. [H10 (FP80-HEX-X87)][assumptions]
is the native result/effect premise, not a proof of lexer composition,
x87 effects or trap order. M111 remains decimal full-ring replacement
only. `align` needed a local solver budget increase.
Wrong fractional accumulation fails verification without an object; a reversed native subtraction fails the x87 suite (53202147757).

**Cross-checks.** 8.64 million raw observations matched (53213622365).
Static and same PIE matched 17,280 finite, 44,544 early and 4,608 control,
trap, errno and flag records (53213470760). The `strtod` unit checked 387
functions; 109 wrong versions were rejected (53211206371).
The verified shard passed 85/85, Cargo, ABI and fuzz replay (53213620419).
Only the x86 `strtod.o` and rustc counterpart changed; dynamic ABI matched
1,649 records (53213620786). Arm's 100 objects, archive and DSO matched
(53211077006); its musl-policy trial cost +128 B/link and is not shipped
(53189796325). All 74 affected public verdicts kept their class. Review
126 found two differences for an unmasked exception that stays pending: the
end pointer was stored after the output cast, and `wcstold` passed its result
through memory, so the trap came before the return. The stage now stores the
pointer before the cast, and `wcstold` shares the entry of `strtold`. The
trap fixture compares the slot and a mark set right after the return; a stage
without the store (53225576099) and the earlier `wcstold` (53234252412) differ.

[assumptions]: ../assumptions.md
