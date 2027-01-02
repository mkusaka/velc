# 0244: Do not outline the x86 printf string view

**2027-01-02 · Trial, not adopted**

Revisit the [all-target outline](0243-outline-printf-string-view.md)
only on x86-64. Keep the old Arm attribute and the same `word` pointer
contract, precision limit and NULL representation. Arm `stdio.o` is
byte-identical under the pinned build.

The scoped x86 real-link size check `53239883639` passed: `printf`
and `snprintf` shrank in both layouts with no writable-data or BSS
increase, and the other measured roots were unchanged. Proof, ABI,
behavior and the `word` precision mutant passed (`53239801740`,
`53239803399`, `53239802363`). But the default-layout bounded `%s` row
in `53239803098` lost 14.0% and 4.459 ns in the paired medians; A/A had
an upper quartile of 1.008. Do not trade this path's speed for the
small link saving or qualify the scoped trial from its size or proofs.
The exact repeat (`53240376020`) passed the speed gate, but it does not
explain the earlier loss outside A/A.

Leave the body inline. Revisit only if a narrower sharing boundary can
keep bounded `%s` fast in both layouts. No runtime change ships here.
