# 0135: Require the verified parts of the tokenizers by name

**2027-01-01 · Adopted**

Keep the coverage rows on the executing Verus helpers, not the raw C
adapters. The byte rows now name the delimiter scans, pointer projection
and slot load/store as well as the token plan and slot transition. The wide
row also names the slot load/store. Neither form establishes caller memory
ownership; the shared byte continuation still requires caller serialization.

`verification/check.py` requires the two newly named report items not already
required there: `verified_scan::scan_reject` and `extent::load`. A verified-item
count cannot stand in for them. `verification/test_check.py` keeps the summary
and name counts unchanged and substitutes a same-named item from another
module, on both report routes. It also requires the coverage anchors to be
among the gate's mandatory items. The fixture tests report consumption, not
Verus or the runtime adapters.

There is no runtime or proof change, no verdict upgrade and no new trust.
Revisit the anchors if a C adapter or a tokenizer's executing helpers change.
