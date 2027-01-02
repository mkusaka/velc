# Pending: Verify the binary32 and binary64 NaN entries

**2027-01-02 · Trial**

`nan` and `nanf` have one unrestricted `const char *` each and no second pointer. Pinned musl ignores the tag entirely. Leave the pointer unused and require no readable tag, disjointness, or pointer loan. Return the exact positive quiet words `0x7ff8000000000000` and `0x7fc00000` through the existing H1 scalar representation transport. This replaces the constant-division encoding check; it does not add a trusted body or change `nanl`.

The first x86-64 trial kept all emitted objects unchanged and passed the native fixture, but the report gate refused removal of two checked delegates from `velc-bytes` (63 of 65 proof items). Keep both delegates in the executing route, now returning the checked integer words, and keep the report gate unchanged. The result proof uses H1; the proof map describes the route through the existing scalar transport as terminating by form.

The next x86-64 trial passed the native fixture, object gate and both postcondition controls. The full build stopped at the real-math source pin. Review both users of `c/src/math.rs`: the `EXP` constants and correction model in `kernel-roundoff.py`, and the cosh/expm1 callers pinned by `cosh_input.py`. Only the two unrelated NaN entries changed; the rest of that file is byte-identical and the generated certificate inputs are unchanged. Renew only that source hash, retain the altered-source refusal, and rerun the Arm certificates.

Flip the lowest payload bit in each actual C entry and require the exact result postcondition to refuse it. Compare the linked C symbols with pinned musl using guarded tags, including an empty string at the page boundary and the pinned implementation's unused null and inaccessible pointers. Check `errno` and the floating environment natively without claiming a Verus model of hardware FP state. The proof-only change requires byte-identical objects on both targets.
