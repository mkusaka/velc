# 0097: Attribute scalar locale, wide and legacy aliases to audited Rust bodies

**2026-12-31 · Adopted**

The caller witness proofs operate on Rust body names rather than exported
ELF aliases. Use native symbol tables to check identity within each archive
member and section, not merely equal bytes or the same member-relative
integer address. For the owned DSO, the public weak function must have the
same dynamic entry. An alias may name a body with relocations or a hidden
canonical label; this is not a proof of instruction semantics.

The 30 scalar ctype bodies in [0034](0034-ctype-vacuity.md) account for
fourteen additional public weak locale names. Run
`python3 verification/asm/ctype_aliases.py ARCH ARCHIVE DSO [DSO ...]`.
The ELF reader checks unique, sized executable bodies and weak dynamic
bindings. Run 52868704696 tested all fourteen and a wrong `isalpha_l`
target (`__isdigit_l`), in 0.057 s x86-64 (archive plus both DSOs) and
0.143 s AArch64 (archive and DSO), excluding the builds.

Run `python3 verification/asm/wctype_aliases.py ARCHIVE OWNED_DSO` and the
same command with `--legacy`. Native run 52876810327 checked both wide locale
aliases and eleven legacy names (nine database and two equality aliases) on
both CPUs in 0.110 s x86-64 and 0.151 s AArch64, excluding the build. The
wide wrong-target map (`wctype_l` to `__wctrans_l`) and the legacy wrong
map (`endutent` to `getutxent`) were both refused.

The x86-64 hosted leaf DSO deliberately omits the wide locale names. Verify
their absence against its own ABI manifest and actual symbol table; use the
owned interpreter as the positive control for the symbol detector. Do not
expect the hosted surface to contain the entire owned libc interface.

These 27 names per target add no Rust bodies or proof obligations. Keep
these checks runnable on demand as well as in the assembly jobs. This does
not test interposition, the hosted library's unrelated surface, or C caller
validity. Revisit if an alias acquires its own body or changes binding.
