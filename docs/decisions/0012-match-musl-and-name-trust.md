# 0012: Match musl and name trust

**2026-12-30 · Adopted**

**Context.** C and POSIX leave choices open; a Linux libc also needs the
observable behavior of a concrete reference. Proof of a Rust function is
not proof of every caller, assembly adapter or system call.

**Tried and found.** The project pairs native runs with pinned musl 1.2.6
and lists measured differences separately. For mapped ELF the targets have
different proof boundaries: AArch64 retains the mapped-file premise musl
uses; x86-64 does additional checks. Tests and verified decisions therefore
cannot be credited as identical proof scope even when behavior matches.

**Good.** One reference anchors ABI, errors, side effects and performance
comparisons. Naming the premise exposes what is tested rather than proved.

**Bad.** A matching reference result does not prove correctness, and some
reference behavior is defective or undefined. Reference-equivalent trust
still needs review and cannot be extended to unrelated paths.

**Decision.** Aim for behavior, speed and linked-size parity on both targets.
Do not add stronger observable caller obligations or behavior-changing trust
than musl uses. Justify Rust-specific premises separately; U3, for example,
concerns erasing ghost arguments. Record justified differences. Glibc is a
secondary speed reference and an independent control, not the parity oracle.

**Revisit if** a reference upgrade or a documented C/POSIX requirement changes
the contract. Requalify both targets rather than silently changing the oracle.

**Evidence.** [Handoff](../handoff-20261229.md#design-and-remaining-work),
[assumptions](../assumptions.md#elf-files-and-the-start-of-a-process),
[differences](../porting/musl-differences.tsv), [pinned reference](../../tools/reference.sh),
[glibc differential control](../../tests/diff/run.sh),
[full run 52839832776](https://github.com/mkusaka/velc/actions/runs/52839832776).
