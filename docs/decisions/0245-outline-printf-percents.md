# 0245: Keep the escaped-percent run inline on Arm

**2027-01-02 · Trial, not adopted**

Try sharing the loop that consumes doubled percent signs in the two
narrow format drivers. Ordinary directives stay inline; a call reads
more pairs only when the first pair is already present. The same
printed-prefix and remaining-input contracts cover the original loop.

Pinned local Arm verification checked 821 stdio items at the existing
budgets, with verifier/rustc object identity. In native Arm links of a
caller that prints a literal percent, the variant grew 168/176 executable
bytes in default/alternate layouts, with no other allocated section
change. The initial link witness counted one percent instead of two;
the corrected witness checked the complete output and return count.

The x86 timing receipt is `53239540204`; the separate exact x86 link-size
probe `53240868104` is tracked by the lane. Keep the supported Arm body inline rather
than grow it for source sharing. No runtime change ships from this trial.
