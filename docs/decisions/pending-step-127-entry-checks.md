# Pending: Restore the step 127 entry checks

**2027-01-02 · Repair**

The isolated sort controls did not reach their proof obligations: the
full core gets Verus's opaque `c_void` declaration from the memory
module, which the isolated crate does not load. Use one test root with
the same type declaration. Keep the five negative scripts' existing
mutants and require their original safety and comparison obligations
before object emission. The pinned Floyd replay predates the new
entry contracts; the global negatives already mount the full core.
The bounded memory fixture runs through Rust/Kani, not the isolated
sort/verifier root. Do not change any of those mounts.

The native sort fixture now covers three zero-count or zero-width calls
and one overlapping-key lookup, bringing its fixed total to 1,161,909. The native
budget and hosted-leaf checks still compare the fixture's exact output
on each provider, and now require the current total.

Reject a missing local I18 on each sort/search entry, even when a callee
still names I18 or the entry names the I19 result condition. Remove the
caller-scope holds for `strlcat` and `strlcpy`: the contracts already
admit the shared no-append case and the one-byte destination case,
respectively. Keep the separate shared-prefix hold on `strncat`.

No product source, generated table or review pin changes. The landing
integration will regenerate the reviewed artifacts.
