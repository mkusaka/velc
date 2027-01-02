# 0278: Try sharing the January base of timezone transitions

**2027-01-02 · Adopted**

The native localtime maps (53268130481 and 53271794568) attribute
1,161/1,112 text bytes to `rule_local` on x86-64/AArch64, before the
calendar work in its caller. Compute January and the leap flag once
per rule pair. The two monthly rules use fixed month offsets from the
same January. The year search and year-boundary correction call the
same January body rather than inlining more copies of the arithmetic.
Keep mapping, tzset globals, signed weekday and wrapped day semantics.

The contracts still state the March-based Gregorian formula. Prove
January-relative offsets and preserve the existing transition/year
controls, adding a wrong post-February leap offset and a leap-February
runtime case. Measure link size and date lookup speed before adoption;
this uses no new C hook or trusted body.

The first expanded fixture (53275844238) stopped at the original fixed
output-size guard. Keep the original matrix exactly; exercise six leap
boundary rows in a separate mode with its own output-size and musl
comparison checks. The first x86-64 proof (53275830135) stopped at the
positive-remainder case of the division-step lemma; make the product
order and division identity explicit without changing executing code.
Native x86-64 size (53275835347) saved 678/680 B in default/alternate
links: text fell 800 B, read-only bytes grew 122/120 B, and data, BSS
and musl sizes were unchanged. The shared January body is 137 B;
`rule_local` shrank to 523 B and `from_rule` to 932 B. Keep the
`month_start` name used by the proof and evidence inventories, with
January as the only directly computed month.

Final-runtime native pairs (default/alternate file-backed savings):

| Target | Pair | Saved | Joint timing gate |
|---|---|---:|---|
| x86-64 | 53278070600 | 678 / 680 B | 24/24 passed |
| AArch64 | 53278357171 | 472 / 488 B | 24/24 passed |

All x86-64 rows met both individual limits. On AArch64, the default
single-thread ordinal case was +0.52%/+1.154 ns, inside the same pair's
A/A ratio quartiles but over the individual ns limit. Other AArch64 rows
met both limits. The x86-64 fixture and leap boundaries passed; AArch64
matched all 1,377 timezone values. Both ran 96 TZ and 108 TZif corpus
inputs with existing exclusions. ARM text fell 584 B, read-only bytes
rose 112/96 B, and data, BSS, unwind and musl sizes were unchanged.

Final verification: x86-64 53278064319, AArch64 53279218836. Assembly:
53278076933 and 53278362319. Focused wrong versions: 53278181968 and
53279226762. All 3,314 source-map rows are identical. Keep the shared
calendar preparation under the joint gate; no new trust or public ABI
changes. Full landing CI is outside this trial.
