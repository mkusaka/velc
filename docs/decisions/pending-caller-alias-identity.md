# Attribute wide and legacy alias names to verified Rust bodies

The caller witness proofs operate on Rust body names rather than exported
ELF aliases. Use native symbol tables to check identity within each archive
member and section, not merely equal bytes or the same member-relative
integer address. For the owned DSO, the public weak function must have the
same dynamic entry. An alias may name a body with relocations or a hidden
canonical label; this is not a proof of instruction semantics.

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

Keep as on-demand evidence joining those aliases to the matching calls and
false-postcondition controls. This does not test interposition, the hosted
library's unrelated surface, or C caller validity.
