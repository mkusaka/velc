# 0113: Check the four naked binary128 forwarders

**2026-12-31 · Adopted**

**Decision.** Use the existing ELF reader and a one-instruction decoder
for AArch64 `B`. Validate the archive's `R_AARCH64_JUMP26` provider and
the interpreter's exact target before pinning the instruction. An SMT
query adds no coverage here: there is no data-dependent instruction or
control flow besides the one unconditional transfer.

**Trial.** Native disassembly in 52927874275 identified all four linked
targets. The exploratory archive extraction selected the wrong member;
the check instead resolves the GNU index and unique definitions. Local
ELF/archive fixtures refused wrong relocation addends, one-word linked
displacements, `BL` in place of `B`, and a moved dynamic export.

**Limits.** The check ends at each target entry and does not prove its
binary128 arithmetic. It assumes normal AArch64 execution of `B` and the
shared reader's linker premises. No tool or runtime dependency was added.
