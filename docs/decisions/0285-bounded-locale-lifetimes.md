# 0285: Native locale selection and release adapters

**2027-01-02 · Adopted**

Compare the Linux LP64 entries with musl 1.2.6
`src/locale/{uselocale,freelocale,newlocale}.c`. The native thread slot is
observed at its instruction boundary; musl's installed global object is
represented by the null selector, while a C global handle is non-null.

Exercise null, the global selector, each built-in locale and arbitrary
other live handle addresses. Only allocated, unselected objects reach the
private release delegate. A default-ctype-only wrong body distinguishes
that built-in from an allocated handle. Check the installed and returned
selectors, unchanged category probes, and errno at the release boundary.
Duplication checks the real allocation and pointer-image write. Its valid
inputs are the global handle or a live locale. Use every built-in source
and enough distinct live maps to represent all category equality patterns;
the entry copies addresses, not the contents of their referents. Check
uninitialized allocated storage, the surrounding guards, a null allocation,
allocator errno and a default-ctype-only copy substitution.

No publication order or allocator lifetime proof is claimed. ELF checks
keep the public and weak alias entries tied to the same bodies.

Keep these names out of COMPLETE until both native targets pass the
positive checks and named wrong-body refusals. The normal C handle,
thread-record and Kani assumptions in `docs/assumptions.md` apply.
