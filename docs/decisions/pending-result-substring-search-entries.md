# Pending: Check the loads in bounded and terminated substring search

**2027-01-02 · Trial**

Keep the native Two-Way routes. Bind each scalar probe to the actual element address, and the Arm first-and-last mask to both readable 16-byte windows. O2 justifies the address, O9 justifies what is sampled, and V10 describes which lanes the two original loads mark. The new mask model and native property check reject OR in place of AND. The source and result can share a single owner at different offsets; a folded text search follows the pinned byte folding rule.

`strstr` and `strcasestr` accept shared terminated views. Binary searches need no byte loan for an empty needle or one longer than the haystack. For an actual `memmem` search the shared views still require initialized bytes, while C representations can include indeterminate padding. Keep the public result partial there. Replacing the initialized x86 prefix-scanner loan with the I15 representation model is a separate refinement, not a condition on the caller. Keep the existing pair-count bound separate from NUL discovery, prefix filters, and hardware cost.

The first Arm verifier run required the window's address bound before computing `pos + gap`; establish it from the loan before forming either address. The wrong scalar address is an admission failure at the load, not a result failure. Keep a separate wrong-byte control that passes admission and fails the result promise. Bind the two Arm operands through `byte_at`, including provenance. At each marked lane, instantiate the byte observations at the two exact addresses; the checked return is the conjunction of those actual values, not a result assigned to the window after the operation.
