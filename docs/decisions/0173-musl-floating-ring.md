# 0173: Use musl's floating ring as the general-path design

**2027-01-01 · Adopted**

**State:** staged Rust port. The wired x86-64 binary80 candidate is under
verification, not a landing. The default candidate dispatches narrow and
wide text and long-double scans through the ring; the exact-IEEE build and
other widths retain their existing dispatch.

On `9b603498`, a run-only x86-64 build substitutes the pinned musl
1.2.6 `floatscan.c` algorithm through bounded text and scanner adapters.
It has one 2,048-cell base-10^9 workspace and one x87 decimal rounder
shared with the pre-collected scanf limbs. The old binary80 and
binary32/64 implementations are absent from these measured archive
links. A one-word decimal front uses the existing scaled normal kernel.

Run 53127684017 measured GNU text bytes: `fscanf` 68,956 → 43,232,
`sscanf` 63,172 → 37,469, `strtod` 20,909 → 13,444, and `strtold`
27,124 → 8,804. The first two reductions (25,724/25,703 B) pass the
20 KB screen. The compiler reported an 8,304 B `decfloat` frame, 176 B
for its rounder and 144 B for the dispatcher, not a whole-call stack bound.
The first diagnostic attempt emitted a panic through iterator length
(53126222755); checked loads fixed it. The next run linked but failed the
long decimal assertion (53126743458): the whitespace adapter evaluated
its read expression twice. The fixed adapter evaluated it once.

All 18 timing inputs agreed before measurement. The frequent cases were
within the main gate, but long decimal `strtod` took 1.257 times musl,
`strtod` subnormal 1.459, and hexadecimal `strtold` 2.868. Do not equate
reuse of the algorithm with equal speed: the bounded cursor, the narrow
fast-path rejection and the tokenizer before scanf still impose costs.
With musl-style optimization flags, run 53129259869 saved 20,628/20,655 B;
long/subnormal `strtod` and hex `strtold`/`%La` took 1.094/1.066 and
1.035/1.213 times musl time. This does not justify per-object build flags.

**Landing order.**

1. On x86-64, switch binary80 byte and wide text plus the narrow and wide
   `%L` scanners as a unit. Keep the lexical, x87 and exception boundaries.
   Remove the compact and streamed workspace paths from default links only
   after proving the corresponding ring properties and checking their
   actual archive reachability. Do not remove their exact-IEEE proofs.
2. Switch the binary64 fallback to that same ring, with runtime precision
   and minimum exponent. Leave the frequent decimal path in front and
   retain the existing narrowed x87 and exception policies.
3. Switch binary32 and delete only the default-mode fallbacks and arithmetic
   no longer reachable from any remaining entry. AArch64 already selects
   its formats in one engine; do not add another engine there.

Each landing must reduce static text by itself, preserve the per-entry
proof-map verdicts and their established properties, and be measured on
both CPUs against main and musl. No landing is justified by the C overlay.
Use the crate's current flags and the standard `MaybeUninit` contracts;
prove which cells have been written before any read, including wraparound,
without treating a partly written ring as a `[u32; 2048]`.

Run 53135314448 replaces only the default binary80 text decimal route with
Rust ring passes and retains the existing x87 staging and hex route. Its
18 timing inputs agreed. With the crate's flags, both scanner links shed
8,832 B and `strtold` shed 9,224 B; `strtod` grew 96 B. This is not a landing:
`fscanf %lf` was 1.0829 times main (IQR 1.0769–1.0882; A/A 1.0098–1.0204).
Short decimal `strtold`, `sscanf %Lf`, and wide decimal `strtold` were
1.7418 (1.7330–1.7635), 1.4936 (1.4719–1.5242), and 1.2530
(1.2378–1.2661) times musl. The two-pass lexical join, scaling termination
and normalized rounding cut are not proved by the pointwise passes.
For the same run, short decimal `strtold` and `sscanf %Lf` took 2.8388
(2.8211–2.8596) and 2.2441 (2.2177–2.2559) times main, respectively.

Profile 53138807351 attributes 1,639/2,048 direct and 1,375/2,048 scan
samples to the inlined decimal path. Hot instructions are in the threshold
checks of normalization, its divide-by-two sweep, and digit packing, not
predominantly in the final x87 stage. The binary64 path's instruction bytes
and scanner object matched main. The changed relocations refer to the same
format bytes and `nan` string at different locations. The `fscanf %lf` timing
shift on that draft is a placement effect, not a dispatcher change.

The first scaled-front draft changed the shared `numeric` instructions
(5,608 to 5,594 B). The next trial (53140112719) left that function and
the binary64 path unchanged: it calls the existing scaled kernel with a
65-bit truncating format. The low bit of the truncated word and its
inexact bit give the binary80 half-cell order; the existing x87 stage
rounds and sets flags. Short and 19-digit `strtold` took 0.6114 and
0.1883 times main; the corresponding `%Lf` cases took 0.7060 and
0.2873. All 20 timed inputs agreed. Keeping the compact route reachable
for reduced x87 precision grew each scanner link by 696 B, and the wide
coefficient case still took 1.2841 times musl. The trial is not a landing.
Grouping nine safe halves and omitting the default compact route in a
run-only build (53140657532) saved 5,664 B per scanner link. Short and
19-digit `strtold` took 0.5595 and 0.2006 times main; wide decimal took
0.8243 times musl. Hex was not changed. The corrected text sticky draft
passed the M110 neighbors and the x87 precision-trap test, but a broader
comparison against main (53142926647) found 342 differences in 27,368
default-PC records (deep zero sign and flags or flags alone), and 1,112
in 28,800 records in the mixed precision matrix. In particular the old
compact radix seed can raise INEXACT even if the returned integer is the
same. Do not enable the draft or remove existing policy on that evidence.

The follow-up (53144859800) restores the deep workspace route and reduced
precision staging and absorbs a carry out of the 65-bit cut before packing
an exact power of two. It matches all 27,368 default-PC and 28,800 mixed-PC
records and the precision-trap matrix. This preserves the observed policy
but costs 136 B per scanner and 1,904 B in the `strtold` link; `strtod` text
size is unchanged. It therefore does not pass the size gate. Keep the
production dispatcher until a smaller path proves the deep cut and
preserves the x87 effects.

**Proof scope.** The draft is not a replacement for the live checks of
binary limb ratios, compact admission and canonical scaling, x87 input
images, wide projection, lexical boundaries or rounding. Start on the
existing ring operations, preserving their exact local obligations.
The tail test distinguishes an exact one-half cell from one followed
by later cells. Proving it at a supplied ring position does not prove
that normalization produced the right position or discarded tail.

**Full ring.** The existing step contracts for ordinary limbs cannot be
applied to the literal musl full-ring merge. Take 2,045 input cells:
`100000000`, 2,042 zeros, `1`, `7`, with the exponent setting the
initial radix position to −9. The third multiplication by 2^29 fills
all but one slot and drops a cell. The bottom two words of that product
are 737,098,268 and 536,733,696: their bitwise OR is 1,073,740,316, above
10^9. The regression corpus includes both signs of this input. The
old exact bounds and proof obligations stay in place. A replacement
needs to model the noncanonical tail and prove its effect at the cut,
or prove that a different tail representation preserves the required
results. Do not assume the merged cell satisfies the ordinary bound or
replace the OR by a bit without proof.

A sticky interval should be stated at an aligned **rounding** unit. It does
not, by itself, give a new floor at every finer intermediate limb boundary:
`1.1` and `1.9` occupy the same unit with sticky set, but after multiplication
by 2^29 they are on opposite sides of 10^9. Also, the literal OR in the
witness above can raise the representative above the true value. Prove
that a discard lies within an aligned cell of the rounding grid before
coarsening the interval. The local coarsening lemma needs only one sticky
bit once alignment is established. Neither example shows a public musl
rounding mismatch by itself.

A separate native witness does: run 53140976347 confirmed M110. The input
`((2^64+5)*5^16446*10^6890-1)e-23336` (with the integer coefficient
expanded in decimal) lies just below the midpoint above binary80
`0001:8000000000000002`. Musl rounds up there; current `strtold` and
`wcstold` round down. The current narrow and wide scanners round up,
like musl. Keep the existing scanner policy distinct from the corrected
text conversion. The witness, midpoint and upper neighbor run against
both providers in the native binary80 suite.

**Capacity bound.** For a *truncating* ring, let `p` be the radix position
in decimal digits, `e` the inverse binary scale, and `L` the number of
retained base-10^9 cells at a discard. Its discard unit is
`d = 2^e * 10^(p-9L)`. The binary80 half-cell grid for a positive exact
value with floor exponent `E` has unit `2^max(E-64,-16446)`. It suffices
that `p-9L <= 0` and `e+p-9L <= max(E-64,-16446)`: the discard unit then
divides the grid unit. A truncation stays in the same half-cell on that
grid, because its lower endpoint is a multiple of `d`. The sticky bit
is the previous bit OR whether the truncation discarded anything.

With a nonzero leading cell after alignment, the representative is at
least `2^e * 10^(p-9)`. For `-5004 <= p <= 0`, `10 < 2^4` gives
`E >= e+4(p-9)`, so `9L >= 100-3p` suffices. For `p >= 9`, `10 > 2^3`
gives `9L >= 91-2p`. At `p < -5004` the operation is still in the
input or upscale phase (`e <= 0`), and `e+p-9L <= -16446` suffices
regardless of the normalized exponent. At input, before alignment, the
lower bound is `10^(p-1)` and the same bounds are conservative. Thus
1,680 retained cells suffice throughout the musl binary80 exponent
admission range for *downward truncation*. It is a bound on equality of
rounding-grid intervals, not equality of every intermediate cell.

A literal OR is not downward truncation. Increasing the capacity from
2,048 to 4,096 does not make it safe: the integer coefficient
`(2^64+5)*5^16446*10^25322-1` with exponent `-41768` is 36,837 digits,
and the 4,096-cell recurrence rounds it up instead of down. With a literal
compatibility ring the proved value must therefore be the value of the
retained, sticky-marked *surrogate*, not a claim of correct rounding of the
original text. The 16,384-byte array alone also leaves no frame space in
the existing guarded 16 KiB test. The ordinary current workspace array is
8,216 B before the caller, other locals and saved registers.

**Current policy target.** Keep `velc_fp_exact_ieee` and its controls in
the separate build. For default x86-64 binary80, target the arithmetic
order and observable effects of musl 1.2.6. Where main and musl agree, the
port may not change the result, errno, flags, control word, rounding or
precision mode, or traps. The decimal target removes the binary80 M107
errno repair; the native hex target removes binary80 M27, M105 and M106
overrides. Those entries still apply to the unchanged widths and builds
until their actual entry changes. A 2,048-cell literal fallback would
retire the default binary80 text correction in M110 as well. None of these
policy retirements is active in the shipped path yet.

Native stack run 53147552641 first passed at 12 KiB for main, pinned musl
and the 2,048-cell trial. Run 53147537019 first passed at 20 KiB for the
4,096-cell trial (including a fault at 16 KiB), and reproduced the
36,837-digit midpoint counterexample. The fixture uses actual guarded
caller-provided pthread stacks. GNU scanner text was 60,516/54,732 B for
2,048 cells and 60,556/54,772 B for 4,096, against 68,956/63,172 B on main.
Both were decimal-only prototypes, not parity claims or release builds.

The 2,048-cell prototype now clears all low zero cells after a multiply,
not just one. A multiply by 2^29 can leave several consecutive zero cells;
keeping them can turn an exact midpoint into an apparent above-half tail.
Run 53150807440 matches all three M110 inputs for narrow and wide text and
scanners with this change. The trim proof preserves the radix value via
`old_coefficient = new_coefficient * (10^9)^removed` and uses only reads of
the occupied span under the pinned `MaybeUninit` contracts. Native x86-64
verification 53151269035 passed, 53151646415 rejected all 31 wrong versions,
and 53152135718 matched the unchanged objects and four linked ELFs. Digit
packing now states the coefficient recurrence before the cap and the
one-bit change to the retained coefficient at saturation. Neither property
composes the complete surrogate value to the final rounding cut yet.

**Native policy and speed trials.** Run 53152062867 used raw `strtold` and
`strtold_l`, without the harness's hex and errno normalization. The trial
matched musl across 27,368 default-PC records and 28,800 mixed-PC records.
Compared with main, 76 hex value fields moved to musl (M27), 12 hex flag
fields moved with it, and 1,848 errno fields moved: 1,788 hex (M105–M106)
and 60 decimal (M107). End offsets did not change. The distinct M110
fixture changed only below-midpoint text results. In 2,880 native range
and trap cases, 824 outcomes moved to musl and the rest stayed equal. An
earlier branch (53151605856) set errno too soon in 32 reduced-PC hex
precision traps. Keep hex tail arithmetic before the early range decision.

Run 53151393046 saved 9,850 text bytes per scanner but was 1.0777 times main
for direct hex (IQR 1.0749–1.0841) and 1.0524 for `%La` (1.0499–1.0580).
It also changed binary64 instructions. In 53151907645, hex staging and
re-reading the prefix accounted for 743 and 378 of 2,048 direct samples.
The follow-up (53152455718) reuses the old prefix window and folds only the
exact 37-bit fraction at PC53/64; PC24 still executes musl's ordered digit
operations. That shape saves 9,082 B per scanner. Its binary32/64 instruction
closures match main and the moved constants are byte-identical. Hex direct
and `%La` now take 0.9969 (0.9885–1.0025) and 0.9867 (0.9823–0.9916) times
main. Short and 19-digit `strtold` take 0.6189 and 0.1980 times main, and
wide decimal takes 0.8916 times main. `%lf` still needs layout checks:
`fscanf`/`sscanf` take 1.0219/1.0604 times prior, with A/A 1.0045/1.0325.
The standalone `strtod` link grew 80 B: the inlined ring division put
extra binary80 vector constants in the shared literal pool (53153418531).
Outlining only the division removes the extra pool and preserves the
binary32/64 instructions. Run 53153900535 saves 9,456 B per scanner and
16 B in `strtod` (59,500/53,716/20,893/19,120 B). Its repeat under the
alternate layout (53154315629) saves 9,440 B per scanner, with direct hex,
`%La`, and wide decimal at 0.9866 (0.9759–0.9941), 0.9780 (0.9711–0.9865),
and 0.9248 (0.8933–0.9445) times main. The same shape repeats the 56,168
records, M110 neighbors and 2,880 range/trap outcomes (53154298957). These
builds have no production dispatcher or verdict change.

The candidate's digit packer relates the occupied cells to the rolling
coefficient of the supplied projection, including the first significant
digit and the capped tail transition. Alignment relates its output to that
coefficient at the original decimal point: padding, trimming, the decimal
division, and a leading-zero drop or an appended carry all rebase the same
value. The x86-64 check (53156541445) verifies these bodies, including the
zero-digit branch marker and the partial-cell multiplication bound. Earlier
attempts stopped at lint/type checks (53155605173, 53155873678), the
saturated postcondition (53156178983), or the missing multiplication bound
(53156378984). This does not verify that a public caller supplies that
projection or that subsequent binary scaling and clipping give the promised
cut.

**Wired trial on main 430d69ec.** Main reports `partly` for safety,
results and termination of the long-double text and scanf entries. The
reason for the narrow text result verdict includes the actual compact
path's exact quotient and half-cell; merely retaining dead proof functions
would not carry that property. A wired trial uses the occupied ring from
text and the scanner's existing initialized buffer without another fill.
Verification 53160990751 checks the new one-word lexical projection,
exact binary value preservation up to a replacement of a low cell, the
retained-cell cut, and the quarter comparison when the suffix is in its
assumed half-cell domain. It does not establish that domain after every
reachable merge or verify the 65-bit scaled kernel's exact cut contract.

The missing ring relation is equality of the terminal three cells,
exponent and occupied-tail class to the literal musl surrogate recurrence
on the same admitted digit stream, including after a noncanonical OR.
The admitted premise M111 (`FP80-RING-CUT`) names exactly that equality:
scaling must have had a nonzero carry at 2,047 occupied cells after trim
(upscale) or head removal (downscale). Lexical clipping and reaching that
occupancy without a carry do not qualify. The native differential matrix
checks observable consequences, including cases just below and at the
first replacement in each direction, the noncanonical OR case, M110 and
traps. It does not prove equality of the internal tuple for every input.
The premise says nothing about correct rounding of the original decimal,
the lexer, memory safety, termination, x87 arithmetic or the fast front.

On the wired draft, 53159082031 repeats the full musl matrix and guarded
stack result; 53161003503 passes the text, scanner and reduced-PC suites.
The Cargo test command passes in 53161383837; the general negative job
refuses the unreviewed sources at its review-pin preflight. The native Arm
object comparison (53161302612) and proofs (53161288504) pass. In the first
alternate layout (53160689418), wide decimal was 1.0295 times main
(IQR 1.0132–1.0459; A/A 1.0027). The profile (53161138797) attributes
700/2,048 direct samples to division and 533/2,048 to digit packing.
Grouping safe halves near the cut (53161903274) brings wide decimal to
0.7688 times main (0.7589–0.7752) with 8,852/8,868 B scanner savings.
For radix `B = 10^9`, after `j` single halves (`0 <= j <= 9`), a cell
with initial value `v` and preceding cell `u` becomes
`floor(v / 2^j) + (B / 2^j)*(u mod 2^j)`. For `j < 9` the second
term is even, so the next half extracts the next bit of `u` without
changing the remainder of the old `v`; this gives the induction step.
It also applies to the implicit zero after the last occupied cell. The
near-cut guards keep the head present, exclude an earlier stop, and
reserve space for the carries. This grouping changes no x87 operation.
The default layout (53162289884) saves 8,875 B per scanner and 16 B in
`strtod`; wide decimal is 0.7512 times main (0.7348–0.7650), and direct hex
is 1.0031 (0.9924–1.0100; A/A 1.0000). The grouped draft repeats the raw
56,168 records, 2,880 range/trap outcomes and M110 cases (53162303274).
The pointwise carry/quotient and merge-frame contracts pass on x86-64
(53162461198, 361 strtod and 126 scan checks). After the visibility fix
(53161887860), alignment hit the solver limit (53162165689). Encapsulating
the pointwise division law resolved that without changing the alignment
obligations. On the proof-only checkpoint, the Arm verifier initially
needed explicit word-mask and quotient/remainder identities in `halve_step`
(53163064351). The repaired checks pass on x86-64 (53164391603) and Arm
(53164620131); the executed shift and multiplication are unchanged.
These are provisional results, not a landing receipt.

**Exact front certificate.** For `word * 10^scale`, take the scaled
kernel's candidate exponent and 64-bit quotient and let `k = scale + 63
- exponent`. The certificate builds the exact ratio
`word * 5^max(scale,0) * 2^max(k,0)` divided by
`5^max(-scale,0) * 2^max(-k,0)`. It returns only when the 128-bit products
and shifts fit, the quotient is normalized, and the subtraction leaves a
remainder from zero inclusive to the denominator exclusive. It compares
the remainder with the denominator minus the remainder, which classifies
both exact and halfway cases without floating arithmetic. No property of
the approximate candidate is a proof premise. The certificate proves the
radix seed and exponent passed to the assembly, not the assembly effects.
The bounded `[-27,27]` certificate sends other scales, unavailable
candidates and longer coefficients to the checked ring. Main's old compact
plan proved an exact quotient and half cell on a wider decimal domain.
The new fallback proves the value of the retained cells without a scaling
replacement and the exact physical terminal cut (three cells, scale and
occupied-tail class), not the old quotient theorem. The old plan is
removed; general lexical composition and native x87 effects remain outside
these contracts.

There is a no-replacement counterexample to treating the ring's cut as
an exact quotient for the old compact domain. `34000000000000000001862645150e-18`
aligns to `[34, 0, 1, 862645150]` at decimal point 18. One upscale gives
`[18, 253611008, 0, 1000000000, 412876800]` with binary scale −29. The
fourth cell is exactly `10^9` because the literal sweep carries only when
the intermediate exceeds `10^9`; the ring never exceeds five occupied
cells. The aligned exact quotient is `0xfd51da8000000001` with remainder
`63/152587890625` of one unit, but the physical cut has `0xfd51da8000000000`
and an above-half marker. M112 adopts musl's result. Native x86-64 run
53173991622 recorded significand offsets from `0xfd51da8000000000` in order
nearest, downward, upward, toward zero: old main `1,1,2,1`; pinned musl
1.2.6 and the Rust ring `1,0,1,0`. All recorded INEXACT, unchanged errno
and the same end character. M111 cannot apply: no carry replaces a cell.

For a normal PC64 cut in this class, let `B=10^9` and `q` be the whole
three-cell seed. A first fractional cell equal to `B` contributes exactly
one. Each later cell is less than `2B`, so their total contribution is
less than `2/(B-1)`, well below half a unit. For `2^63 <= q < 2^64`, both
`q+1+rest` and the surrogate `q+3/4` round to `q+1` in nearest mode,
including a carry into the next binade. At `q=2^63-1` the lower neighbor
of `q+1` is half a unit away; `q+3/4` is its midpoint and ties to the even
`q+1`. The last ordinary half cannot give a smaller whole seed in this
class: before it the three-cell limit was exceeded, so the value after
halving exceeds `2^63-1/2`; prior to any division the upscale stops with
a head of at least 18. A nine-half group cannot finish from a point
above 36 and cannot remove a head at 36; at point 27 it requires a head
of at least 9,216 and leaves at least 18. The tiny suffix bound then
gives `q >= 2^63-1`.
This explains nearest on this class, not all arithmetic orders or machine
states. The native directed search (53174320353) checks 4,418,602 nearest
results, offsets, errno and flags: main, draft and pinned musl all agree.
It steps through scales −315 through 240, coefficient sizes through 92
digits, candidates immediately below/at/above dyadic halfways, binade
carries, both signs, and neighbors of the literal `10^9` carry threshold.
The fixed differential corpus retains those carry-threshold neighbors.

With main `6f7e6747`, the first native certificate trial 53169226764
saved 8,475 B per scanner. Short and 19-digit text took 0.7291 and 0.2207
of main; the same 19-digit scan took 0.3274. The wide case took 0.7642 of
main; the `e-300` case took 1.0314 of main and 0.8017 of musl. The first
native proof attempt failed Rust formatting, and the next refused two
unneeded imports and style lints. With explicit verified branches the
x86-64 build passed (53168988371, 378 strtod/126 scan checks) and 38/38
mutants were rejected (53169223266). That variant passed the raw native
matrix and guarded stack (53169226739); Arm verification 53169354770 and
object/four-link byte identity 53169356708 passed. These run branches
precede the final handoff checks.

The runtime candidate with the old compact plan removed has paired
measurements in 53176200782. Both link layouts run on one machine with
the same pinned main and musl, plus identical-binary controls. The
standard layout saves 8,427 B per scanner; the alternative saves
8,438/8,426 B. In the two layouts short text uses 0.7665/0.7605 of
main's time, wide 0.7475/0.7477 and hexadecimal 0.9102/0.9690. Direct
hexadecimal is still about twice musl's time. The archive closure check
finds no change to binary32/64 instructions or effective relocation
targets. Native Arm 53175826804 compares both objects and all four ELFs
byte for byte against main.

The first full verified x86-64 build found four stale entry ledger rows
(53176075272); the corrected rows had to be in order (53176879739).
Neither failure was a proof rejection. The Arm mutation run found 15
binary80 ring mutations in the common list (53176352800); the module
is not compiled there. All 15 are kept on x86-64; the shared `limbs.rs`
mutants stay on both targets. The broad x86-64 trial (53175823788) passed
54 of 55 commands. The remaining check expected the old second M27
binary80 tie result. Native 53177324348 established that the two
nearest results are `0x40000000` and `0x40000002` units, not main's
`0x40000001` in both cases. The fixture applies that expectation only
where `long double` is binary80. A read-only proof-map comparison after
updating the affected trust annotations found unchanged safety, result
and termination labels for 70 public-name/target rows. That check is a
ledger consistency check, not a replacement for the narrower result
contract or for native evidence.
