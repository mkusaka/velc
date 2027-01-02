# 0215: Verify the AArch64 wide-string zero-mask adapter

**2027-01-01 · Adopted**

The ranked SSE2 key mask is shared by the typed string loan and the
separate byte-range memory model. Leave that bridge for a shared witness
rather than add a second machine body or an unverifiable loan. This slice
uses the existing wide-string extent to prove `zero_marks` passes the
actual aligned, page-local operand with its provenance. V5 describes only
the word lanes in the view; I16 supplies the same load boundary as before.
`zero_words` keeps the exact LDR/CMEQ/XTN/FMOV instruction template.

The first trial proved the clean Arm unit and emitted the same Verus and
rustc objects (53201322002). Its mutant tried to execute a ghost pointer,
which is a compile failure, not a refusal. Perturb the actual executable
load address instead. The native control replaces the zero test with a
greater-than-zero test; it must fail the visible-lane comparison. The
first whole-product run (53202246853) stopped at compilation of a unit
outside the core. The shared block module is also mounted by stdio, which
has no core `Extent`; keep the extent in the string adapter and pass its
borrowed points-to map to the shared leaf. Its native product matched the
base, but separate quantifiers for the loan and leaf did not discharge the
proof obligations (53203938541). A shared predicate resolved the leaf's
precondition but left the bridge assertion unproved (53204947199). Match
the trigger of the bridge's quantified facts to the shared predicate's
map membership and cells, not just the values in the view.

Arm core and stdio then verified with identical Verus and rustc objects,
and all 112 Arm unit objects and 13 packaged paths matched `c9110769`
(53205719500). The trigger change also changed the helper receipt, so
renew it before running contracts. The assembly suite and both wrong
versions passed: the wrong aligned address failed the leaf precondition,
and the wrong comparison failed the lane check. All 20,000 word-mask
cases and 65 statically linked guard-page cases passed (53206554538).

On x86-64 all 222 paths matched in each default, SSE2, AVX2 and direct
profile, and assembly passed (53202251451). Plain Cargo and global
negatives passed (53202255225, 53202258870). Only four AArch64 safety rows
move to `proven by Verus`: `wcslen`, `wcsxfrm`, `wcsxfrm_l` and
`__wcsxfrm_l`. Results and termination are unchanged.

`zero_marks` is compiled only on AArch64. The common coverage row uses
`wide::forward` and the public entry as its cross-target witnesses. The
Arm proof of `zero_marks` and the mask assumption stay in the target
proof map. The x86-64 coverage gate refused the earlier common
`zero_marks` anchor on step 126 (53208848968).
