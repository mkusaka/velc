# 0183: Credit the scalar pthread attribute readers

**2027-01-01 · Adopted**

The six scalar getters write the full reported C field and return zero.
The caller lends a live initialized attribute and the separate output
field (I1); only the write permission erases at the C ABI (U3). In
particular the priority getter writes the priority field, not a private
stack or scheduler record. No claim is made about later thread creation.

The nearby stack-address getter already checks the nonzero-top arithmetic
and preservation of both outputs on error, but it only checks the
returned address numerically. Leave its x86-64 result partial; do not
credit C-pointer provenance from integer arithmetic or native parity.

Flip each live scalar store operand and require its postcondition to
fail. Retain the pre-existing wrong-loan refusal. Check the native tests
and exact premise IDs on both CPUs. Only the six x86-64 results are new.
