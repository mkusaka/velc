# 0163: Prove wide descriptor names and their locale aliases

**2027-01-01 · Adopted**

musl 1.2.6's `iswctype.c` names twelve classes and `wctrans.c` names
`toupper` and `tolower`. The specified strings return their corresponding
opaque descriptor; any other spelling returns zero. The locale forwards
ignore their locale argument. An opaque descriptor is a tag, not a
promise of readable storage at that address.

Keep the executing tables, first-match search and pointer construction.
The proof now relates the selected row to the fixed public name lists,
without an existential table in the caller-facing result. A hit returns
only the matching nonzero tag, and zero implies none of the specified
names matched. The original loan covers only the C name through NUL.

Controls corrupt the selected tag, the native result or forwarding
result, and a copied weak definition. The existing wide fixture exercises
both locale names and the descriptor callers, and the archive/DSO checks
bind each weak entry to its proved body on both targets. Run all gates on
the combined result-B tip.
