# Decisions

Record a trial or a choice between tools in the same change. Use one
`NNNN-short-title.md` per decision, under 60 lines. State what was tried,
what was found, the benefit and drawback, the decision and what would change
it. Cite repository evidence. Mark refusals and failed trials; do not invent
missing reasons or numbers. Link replacements to superseded records and back.

| Date | Decision | State | Summary |
|---|---|---|---|
| 2026-12-31 | [0001 Use several proof tools](0001-use-several-proof-tools.md) | Adopted | Keep independent, overlapping checks and name exactly what each establishes. |
| 2026-12-30 | [0002 Work in vertical slices](0002-work-in-vertical-slices.md) | Adopted | Follow one C path, move only what it needs, and measure both targets. |
| 2026-12-28 | [0003 Move units bottom-up](0003-move-units-bottom-up.md) | Schedule superseded | Keep downward crate boundaries; no migration-first schedule. |
| 2026-12-30 | [0004 Land only the reviewed, tested SHA](0004-land-only-reviewed-tested-sha.md) | Adopted | Require independent review and full evidence on the same commit. |
| 2026-12-30 | [0005 Share fresh CI artifacts](0005-share-fresh-ci-artifacts.md) | Adopted | Build once per full run and start independent checks alongside it. |
| 2026-12-30 | [0006 Route native CI runners](0006-route-native-ci-runners.md) | Adopted | Preserve native defaults and qualify alternate runner classes. |
| 2026-12-31 | [0007 Pin reviewed trust inputs](0007-pin-reviewed-trust-inputs.md) | Adopted | Check the whole inputs and review changes before repinning. |
| 2026-12-30 | [0008 Regenerate tables at integration](0008-regenerate-tables-at-integration.md) | Adopted | Reconcile target rows and regenerate from the combined source. |
| 2026-12-31 | [0009 Make the wrong version fail](0009-make-the-wrong-version-fail.md) | Adopted | Require a passing original and rejection at the intended obligation. |
| 2026-12-30 | [0010 Pin Verus on both targets](0010-pin-verus-on-both-targets.md) | Adopted | Qualify upgrades with object comparisons and controls on both targets. |
| 2026-12-28 | [0011 Keep the view library experimental](0011-keep-view-library-experimental.md) | Refused | Keep the experiment out of shipped proofs; do not assume the RC11 cycle rule. |
