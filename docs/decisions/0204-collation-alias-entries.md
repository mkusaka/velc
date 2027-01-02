# 0204: Check both public aliases in the hosted and owned DSOs

**2027-01-01 · Adopted**

Review 125 found that the hosted x86-64 library exports the narrow and
wide collation pairs, but the legacy alias gate checked only the archive
and owned DSO. Worse, it matched only the weak dynamic name to the
checked body. Check the collation subset in the hosted library and bind
both dynamic names to the checked static entry in each library that
exports them. A scratch ELF retargets only `__strcoll_l` to the existing
`__wcscoll_l` span. The weak entry, name, type, binding, and visibility
stay fixed; refusal must identify the changed strong dynamic entry.

The common gate now checks both exported names of the legacy database,
collation, thread and integer aliases and of the wide descriptors too.
`stpcpy`, `stpncpy` and `strchrnul` have private owners: their public
names are compared with the private bodies, and a dynamic export of an
owner is refused. On x86-64 the collation and string subsets run for
both libraries of all four profiles. The standalone scalar ctype checker
had the same weak-only comparison and now checks its strong names in
both DSOs. `__velc_equal` is intentionally private, so check the two
public aliases against its static body and reject an export of the
owner. The older utmp-name test compares both public weak entries and
checks the private body in the archive; it has no public strong name
with this specific gap. No product code, ABI list or pin changes.
