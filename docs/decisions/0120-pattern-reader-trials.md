# 0120: Prove the repeat count of regcomp in Lean; refuse two Prusti trials

**2026-12-31 · Adopted**

**2026-12-31 · Adopted with refusals**

These trials reuse the pinned tools of
[0039](0039-independent-rust-provers.md). No shipped Rust changes.

## Adopted: the repeat count in Lean

Verus proves one step, `accum`: a digit added to a value of at most 255.
The loop `count` in `parse.rs` and `byte_at` have no Verus contract. The
theorem `count_exact` adds, for every byte slice and every `usize` cursor,
also past the end, and with termination:

- no digit gives no number and the same cursor, which differs from zero;
- otherwise the result is the value of the maximal digit prefix and the
  cursor after it, if that value is at most 255 (`RE_DUP_MAX`);
- otherwise the result is `REG_BADBR` (10).

The statement is written from POSIX intervals and `parse_dup_count` and
`parse_dup` of musl 1.2.6. Musl hands the oversized value to `parse_dup`,
which refuses it; Velc refuses it at once. Delimiters, the order of the two
limits, BRE and ERE syntax and the compiled expression are not covered.

The driver compares `count`, `accum`, `byte_at` and `BADBR` with the
shipped text. Trusted are Charon, Aeneas, its Lean model of Rust scalars and
core, and one model written here, `Option::copied`. The theorem uses only
the standard axioms of Lean. Two wrong versions must be refused by the source
comparison and by Lean at a named line: a limit of 256, and a loop that stops
at the digit 9.

Run 52978613240 took 126 s for this scope and 238 s for the whole job, with
the first control only. The scope runs on pushes to
`work/pv-second-regex-count-stage*` and by hand with `regex-count` or
`all`; the routine proofs are unchanged. Earlier runs left result and branch
obligations open or failed on deprecated lemmas (52928319386, 52929246754,
52930123677, 52931051101, 52977934238). They are not counterexamples.

## Refused: the same count in Prusti

Prusti proved the value just before `Option::map` but not the value that is
returned (52926119621, 52926713361). The Lean proof replaces the trial.

## Refused: the inner bracket token of fnmatch in Prusti

The trial asked that `special` finds the first closer of `[:`, `[.` or
`[=`, or none. Index arithmetic passed, the clause for rejection did not
(52926227636, 52927005246). Prusti refused added `PartialEq` models, since it
already specifies those methods (52928067772, 52928575628). Assertions on each
exit passed, but the clause stayed open (52929236524, 52930112029). The last
runs show the cause: after `*p.get(i + 1)?` the fact that the index is in
range is lost (52930667199, 52931203107). This is a limit of the proof, no
difference to musl and no defect. The files are not kept. A release of Prusti
that keeps this fact, or a translation to Lean as above, would reopen it.
