# Count equal-word runs for four-word wide needles on Arm

**2027-01-01 · Shape-specific trial refused; general replacement under test**

The step 111 survey (53089213827) found Arm `wcsstr` 13.6% slower on
late, overlapping four-word needles. The generic search screens by the
first word and compares the same suffix again at each overlapping start.
musl 1.2.6 (`src/string/wcsstr.c`) checks the right half first using its
critical factorization.

The held run counter in `crates/velc-string/src/wide.rs` worked as follows: for three equal
words followed by a different word, count the current equal-word suffix
and test the following word. The invariant gives the exact preceding run,
proves that earlier starts failed, and stops at the first NUL. Other needles
and x86-64 keep the generic search. No new trust: the existing C view and
word-load contract still delimit the proof. The wrong version requires
four predecessors instead of three and was rejected in the changed
function (53124810063).

The explicit-warmup and zero-initialized rolling windows (53092365157,
53121507573) reached about 170 μs on the long Arm case; the run counter
supersedes both and leaves other four-word shapes on the generic route.
Outlining the rolling window slowed the Arm searches (53122372037).
Unconditional last-word screening reached 101 μs but slowed a sparse
four-word search by 2.69 μs (53123352831); keep the old route for that shape.

In the paired static survey (53124504712), Arm `wcsstr/100000+0` was
236.4 → 85.2 μs versus 208.1 μs for musl. The existing ten-shape matrix
preserved the sparse case. Arm `wcsstr` links at +108 B of text over the
base; isolated `strtol` is unchanged. x86-64's baseline and candidate
archives are byte-identical. These are workload measurements, not a
universal wide-substring performance claim.

Placement only: the Arm 112-byte padded link moved string formatting by
+2.92 ns and `pow` by +1.24 ns, unlike the unpadded and 96-byte links;
with 112 extra bytes on the base (53125460365), paired deltas were −0.43
and +0.12 ns at the affected layout. Neither calls the changed search.

Verified and compared with rustc on AArch64 53124482126 / x86-64
53124491057; assembly AArch64 53125122709 / x86-64 53124820300. The
static and PIE fixture passed on both targets in 53124504712. The fixture
uses four nonzero letters even when `WCHAR_MIN` is NUL and names Arm's
binary128 compiler helpers in the static link maps. GNU linker stubs are
not counted as a provider.

The 160-case matrix (53126337691) found 47 generic Arm losses: 24 for
`a..ab`, eight for `ab..b` and 15 for `abab..c`. The held change fixes four
of those cases and leaves the worst 16-word case about 902 μs behind
musl. Refuse the specialization and retain the fixture. Trial one general
last-word screen: check the prefix only after the last word matches, and
validate the initial window without reading through NUL. The first runner
(53127242253) stopped before timing: the generated Arm archive named the
new private callee, but the checked entry list still named the old one.
With that fixed, all 160 cases met musl (53127964230), but natural text and
some `ab..b` cases lost against the old search. Refuse the last-only route.
Looking ahead after each head hit (53128775563) lost every `a..ab` case to
musl and its proof failed. Switching after two deep failures (53129618218)
still lost on 16 pathological and 19 common cases. A low-diversity prefix
selector also failed (53130413180). Checking both ends reached musl on all
160 cases, but natural text still lost to the base (53131152536). Try a
four-word scalar loop (53131866165) still lost 13 natural cases and 20
`ab..b` cases versus musl. Next, on short needles switch to the first-word
scan if a tail hit fails the head test; keep the same earliest-window
contract when switching.
