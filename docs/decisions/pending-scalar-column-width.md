# Pending: Bind the scalar column width to musl's unsigned tests

**2027-01-02 · Trial**

`wcwidth` takes a `wchar_t` by value and has no pointer parameters. Compare the exact native 32-bit word as pinned musl does, on x86-64 (signed `wchar_t`) and AArch64 (unsigned). The packed middle band still uses the finite interval data regenerated from the pinned reference. Prove the ASCII mask and the high-word mask and unsigned-subtraction tests equivalent to the executing classifier's ranges, including all high-bit signed encodings. No locale state is read. Keep the classifier and its decreasing binary-search interval unchanged.

Exercise the return postcondition by flipping one bit in the actual C entry, after the helper proof. Keep the pinned native width corpus, regenerate and compare the finite cells, and compare executing objects against the current landing base. This step proves the scalar result; it does not change the separate bounded string sum or its documented overflow behavior (M64).
