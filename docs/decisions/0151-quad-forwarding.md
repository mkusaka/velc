# 0151: Keep the checked quad tail branches out of Verus claims

**2027-01-01 · Refused**

On AArch64, `ldexpl`, `nexttowardl`, `llrintl` and `llroundl` have distinct
entries with one tail branch each. The existing `quad_forward.py` check
matches the named archive relocation, linked target and branch encoding.
Its wrong target, addend and link-bit versions fail. This establishes the
branch's entry-frame behavior; it does not prove the target's Rust code.

A small native trial (53151184928) attached a Verus return contract to a
naked branch with a verified identity target. Rust rejected the resulting
function with E0787: the naked body must contain only its `naked_asm!`.
That is a tool refusal, not the rejection of an incorrect tail branch.

The real targets, `scalbnl`, `nextafterl`, `lrintl` and `lroundl`, also lack
Verus contracts covering these C calls. The shipped symbol references name
them even where the source proof map does not follow the macro operand.
Do not award a whole-entry safety verdict by skipping those callees or by
trusting one wrapper as a substitute for them. Retain the existing bytes,
assembly checks and verdicts. Revisit when the compiler can verify the naked
form or when a verified wrapper and verified targets can be qualified with
an identical object comparison.
