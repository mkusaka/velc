# 0173: Use musl's floating ring for x86-64 binary80

**2027-01-01 · Adopted; earlier trials refused**

**Tried.** A pinned C overlay met the size screen but could not ship
under the Rust implementation policy. Per-object size flags still slowed
some cohorts. A 4,096-cell Rust ring did not cure the long midpoint
mismatch and increased the guarded stack requirement.

**Decision.** Share one 2,048-cell Rust ring and musl-order x87 stage
across default binary80 text and `%L` scanners. Use `MaybeUninit` and
read only proved occupied cells. Keep the allocator, scanner window,
and direct decimal scan unchanged. Leave exact-IEEE and binary32/64
on their separate routes.

**Proof and limits.** The live one-word front checks a candidate's exact
quotient and half-cell on scales −27 through 27; it does not assume the
candidate is correct. The fallback proves value preservation of retained
cells without replacement and the physical terminal cut, not the wider
exact-quotient theorem of the retired compact plan. The [assumptions]
record names the admitted post-replacement equality; general lexical
composition and the native x87 effects are not covered by these proofs.

**Benefit.** Before the repair, the [paired x86-64 run][pair] saved 8,427 B
per scanner (alternate `fscanf`/`sscanf`: 8,404/8,420 B) and 5,668 B in default
`strtold`. Separately, the [repair pair][repair] grew default `fscanf`/`sscanf`
by 344/360 B and alternate by 360/360 B, without changing `strtod`/`strtold`
text sizes. The pairs have different layouts; do not combine them. Before
repair, short, 19-digit, and wide binary80 calls took respectively
0.7652/0.7611, 0.2463/0.2409, and 0.7473/0.7550 of main's time in the two
layouts. `%lf` stayed within the identical-binary controls. The [Arm
object and link comparison][arm] found no change.

**Prepacked scan control.** Long `%L` items try the same `lnz`/radix
small-integer operation before scaling. At PC24 the scale route can
round even a string spelling `1` with trailing zeros. The native
window matrix matches 792 result/position/errno/flag records at all
PC/RC settings (53197504618). At the separate hexadecimal policy edge,
musl and default produce two subnormal units; the IEEE override produces
one, and the fixture checks each result and its flags. Live controls now
reject an extra halving in the ring divisor and a three-quarter x87 tail.
Retire old bounded-PC, range, near/deeper minimum and floor-stage mutations;
keep their native matrices. Replace dormant hexadecimal bias/early-range
controls with a retained-bit rejection at the live ring window.

**Drawback.** The `e-300` case took 1.0307/1.0486 of main's time but
0.8153/0.8165 of musl's. Direct binary80 hex remains about twice musl's
cost. The [native behavior run][behavior] checked 56,312 default and
reduced-PC records, 2,880 range/trap outcomes, and over 4.4 million
directed nearest cases; the guarded stack threshold remained 12 KiB.

**Revisit if** a shared binary32/64 route or smaller workspace reduces size
without losing speed, established properties, or native boundary parity.

[assumptions]: ../assumptions.md
[pair]: https://github.com/mkusaka/velc/actions/runs/53180376733
[repair]: https://github.com/mkusaka/velc/actions/runs/53198213848
[arm]: https://github.com/mkusaka/velc/actions/runs/53180683852
[behavior]: https://github.com/mkusaka/velc/actions/runs/53180376719
