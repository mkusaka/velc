# 0279: Keep the raw errno recorder compatible with initialization checking

**2027-01-02 · Adopted**

The complete x86-64 baseline selection in run 53270799434 reached the
inherited `filesystem_view` harness and two of its wrong bodies. Kani
0.69's initialization pass rejected a pointer to the raw errno recorder's
`Option<i32>` because its variants have different padding. Those failures
did not reach the intended filesystem assertions and are not refusals.

Represent the recorder with an initialized presence bit and errno word.
The disabled state still makes no claim about incoming errno. Enabling it
still records the whole incoming value and checks equality at the raw
boundary. Keep initialization checking, all outcomes and caller frames,
and all existing named refusal conditions.

Scope: complete native Linux x86-64 and AArch64 default bounded selections
on the current step-129 tree. Only the Kani recorder changes; no shipped
object, ABI, proof scope, reviewed table, or trust assumption changes.
The Kani, native instruction and kernel assumptions in
`docs/assumptions.md` and `verification/README.md` still apply.
