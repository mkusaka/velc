# Connect the locale ctype vacuity witnesses to ELF aliases

The scalar ctype audit in 0034 checks the Rust definitions, not the fourteen
public weak locale aliases. The aliases have no additional Rust body on which
to run a second `ensures false` mutant. Check instead that each alias selects
the exact entry of the definition whose Rust contract was audited.

Use `python3 verification/asm/ctype_aliases.py ARCH ARCHIVE DSO [DSO ...]` on
the native build artifacts. The existing ELF reader requires a unique body
in sized executable bytes and verifies that the alias has the same section
and address, rather than only equal bytes or equal member-relative zeros.
For a DSO the public weak, default-visible function in the dynamic symbol table
must also have that address. The wrong map from `isalpha_l` to `__isdigit_l`
was refused in local ELF archive and DSO fixtures on both architectures;
the positive fixtures took 0.070 s x86-64 and 0.041 s AArch64. Native run
52868704696 checked all 14 aliases and the wrong target in the x86-64
archive and both DSOs (0.057 s), and in the AArch64 archive and DSO
(0.143 s), excluding builds. The audited Rust source blob is unchanged.

This is an artifact check, not a C caller-witness proof. It does not cover
interposition, alternate builds not tested here, locales, or the compatibility
table. Keep as the evidence joining those names to the Rust audits; revisit
if an alias becomes a distinct body or intentionally changes binding.
