# Pending: Bind zero and key masks to the borrowed byte view

**2027-01-01 · Trial**

Pinned musl's `strchr`/`index` select the first occurrence of the
converted byte and return null if absent. `strchrnul` uses the same
search but returns the terminating zero on absence. The reverse
spellings select the last occurrence, including the terminator when the
key is zero. The proof identifies the returned address and its source
provenance, not just its integer offset. The same mask closes the
maximal accepted prefix (`strspn`) on AArch64, and the maximal rejected
prefix (`strcspn`) and first set member (`strpbrk`) on both targets.

Verify the actual address transport into the one-input assembly mask.
The x86-64 MOVDQA route explicitly checks 16-byte alignment, rather than
inferring it from page locality. I14/I16 supply the initialized view and
mapped page. O2/O3 cover scalar address and byte reads, and U3 erases the
loans. V7 is the AArch64 byte-mask interpretation, limited to lanes in
the view. On x86-64 the proof uses the shared V6 borrowed-key leaf, with
zero as the key for the zero-only route. The source-pinned lane lift distinguishes zero-only and zero/key
masks; a changed key operand and changed native OR must both fail their
respective checks. Exercise the checked entries on either edge of a page.
The two-input stop mask and scalar observation are unchanged. The first
x86-64 typed wrapper depended on the string module, which stdio does not
mount. Use the shared SSE2 byte-permission contract instead of a second
trusted wrapper in the string block module.
The first working x86-64 proof changed `memmem`, `strnlen`, `copy_string`
and `quiet_end` bytes in both copies of the core object in every profile.
Keep the original wrapping subtraction (O7) and original SSE2 dispatch
and instructions. The string-specific contract binds those operations to
the actual borrowed view without changing the raw memory route.

On x86-64 the zero-only mask also completes the source scan used by
`strcpy` and `stpcpy`, with the N byte-store premise O6. AArch64 reverse
search, AArch64 two-window copying, and `memchr`/`memrchr` use separate
raw leaves; they do not inherit these result verdicts.
