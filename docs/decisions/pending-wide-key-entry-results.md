# Pending: Verify the first and last wide key entries

**2027-01-02 · Trial**

`wcschr` and `wcsrchr` have one unrestricted source pointer and a scalar `wchar_t` key. The source need only be readable and initialized through its first NUL; there is no second pointer to separate. Compare all native 32-bit word values without a locale conversion. Return the actual address and provenance of the first or last matching element up to and including that NUL, or null if there is no match.

The search already has a decreasing scan with exact index postconditions. Discharge the scalar reads on that route by applying the original cell permission to the verified address, without the O2 pointer-add body. Keep the shared narrow and wide length entries' own contracts unchanged. The executing wrappers use I14 and U3 and must report verified safety, result and termination on both targets.

Swap the first and last search separately at the two entries and require their result postconditions to fail. Compare with the pinned musl static and same-PIE fixture on both CPUs, including empty strings against a guard page, high-bit words, absent keys and the terminating NUL. Compare emitted objects against the actual base; do not trade unrelated native changes for a stronger verdict.

The first trial proved the entries and refused both wrong versions on both CPUs; pinned-musl guard parity passed. The native gate refused changes to the substring entry as well as the intended key entries, and the Arm lint also refused the core import order (the core uses edition 2021). The direct byte address emitted the same changed code and failed to prove pointer equality. Keep the prior checked address calculation but leave the substring route on the original kernel. The forward kernel serves the first-key entries; the measured reverse scan records the last hit. Compare the intended entries' speed and size against the landing base on each native runner, with identical-binary controls.
