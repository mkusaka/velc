# 0286: Native number adapters

**2027-01-02 · Adopted**

Compare the native Linux LP64 entries with musl 1.2.6 in
`src/time/difftime.c`, `src/misc/a64l.c`, and `src/malloc/reallocarray.c`.
Do not promote a result without the native harness and its named wrong
body on that target.

For defined `difftime` subtraction, use a widened signed difference and
check the actual operand and returned bits at the register conversion.
H4 remains the assumption about FPCR or MXCSR, rounding and flags.

Check `l64a` at first use and against an arbitrary prior serial image.
Only the encoded prefix and NUL may change; test that writing the whole
buffer is refused. No concurrent access or publication claim.

The mathematical size product gives musl's overflow decision without
introducing a division into the model. Check the real reallocarray entry's
zero-size and normal delegation, all allocator reply words and errno,
plus overflow before any delegate call. The allocator itself is outside
this adapter's claim. Native asm run 53290673775 refused the first
archive identity check: the strong allocator entry and its private body
are deliberately split into two copies for interposition. Check the
actual executable bytes and relocations of both archive spans using the
independent archive reader, and refuse a wrong private body. In the DSO
still require the same entry address. The normal native toolchain and
foreign-boundary assumptions in `verification/README.md` and
`docs/assumptions.md` apply.
