# State the wide-string copy results at the four entries

Trial the existing measured `copying` and `copying_end` proofs at the C
entries rather than adding another copy implementation. `wcscpy` and
`wcsncpy` return the original destination; `wcpcpy` and `wcpncpy` return
its first copied zero or, for a full bounded copy, the one-past address.
The source view ends at the first zero or the bound. The writable loan
admits uninitialized words, zero-count pointers with no storage, and no
write beyond the copied terminator or the padding bound. Existing I14,
I16, O2 and V5 remain; V18 names the existing AArch64 four-word bridge.

Keep only a candidate whose executing proof and wrong versions pass on
both targets and whose native code and ABI do not drift without a full
speed and size qualification.
