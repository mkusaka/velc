# 0036: Check a small instruction subset over the library's bytes

**2026-12-31 · Adopted**

Verus does not see global assembly or the instructions emitted by LLVM. Start
with the two Linux `rt_sigreturn` restorers, where there is no loop, call or
relocation in the entry. Check the exact bytes that the library has, separately
from whether Linux correctly handles the signal frame.

- **Trial:** cross-assemble the two existing `global_asm!` variants, disassemble
  them, and check the ELF object, archive and linked DSO with QF_BV in Z3. Check
  the published musl 1.2.6 archive against its SHA-256 before assembling its
  reference entries. The local check of three artifacts per architecture,
  including three queries per artifact and the hash control, took 0.67 s on
  x86-64 input and 0.39 s on AArch64 input (one local AArch64 machine).
- **Isla/Sail:** inspected Isla at `e9b5d945394277656593a0d429466d7fa0a2b4b3`
  (BSD-2-Clause), including its footprint example and build instructions. The
  companion snapshot inventory at `d8b31014643035a3b11071e56ef30001de3f52ab`
  includes AArch64 but not x86-64. The documented local route needs a Rust build,
  shared Z3, ISA models and configurations; the footprint example summarizes one
  instruction, not a Linux syscall contract. Not built or benchmarked here.
- **Decision:** use a fail-closed byte decoder and a small SMT-LIB encoding for
  this entry. Reuse the MIT-licensed Z3 from the existing SHA-256-checked Verus
  release in CI (Z3 [4.16.0](https://github.com/Z3Prover/z3/tree/z3-4.16.0));
  no new provisioner or runtime dependency. Z3's documented SMT-LIB input
  keeps the model independent of its Python bindings.
- **Tradeoff:** there is no second ISA semantics in this check. The decoder and
  instruction effects are handwritten and trusted. On this tiny prefix the
  instruction restrictions do most of the work; the solver independently checks
  the encoded syscall arguments. The known wrong-number control must return
  SAT; the harness does not request a model. Unknown instructions or
  relocations are refused, not skipped.
- **Memory frame trial:** absolute 64-bit address expressions for AArch64
  `memset` gave a 45 s solver timeout. Carrying the same modular base separately
  from buffer-relative offsets finished the archive/DSO fixture pair and
  controls in 11.57 s, without imposing a length bound. Use relative terms for
  those fragments; a nonwrapping object remains a premise of the frame check.
- **Revisit:** use a broader validated semantics when many more instructions,
  particularly vector and x87 instructions, would need handwritten effects, or
  if an executable Sail setup for both targets fits the CI budget.

Evidence: `aacdb41a4a2ad81c632374149bfbbff560287a84d5af4c434ea6d5ae45e7aea8`
contains the source and controls in [`verification/asm`](../../verification/asm).
Public work run [52848999125](https://github.com/mkusaka/velc/actions/runs/52848999125)
checked the x86-64 archive and DSO for all four rustc build profiles in
0.07–0.08 s per pair. The AArch64 job of
[52848602379](https://github.com/mkusaka/velc/actions/runs/52848602379) checked
its archive/DSO pair in 0.23 s. The existing tool bundle reported Z3 4.16.0
on both architectures in [52849476077](https://github.com/mkusaka/velc/actions/runs/52849476077).
The comparison and exact scope are in [the machine-code readme](../../verification/asm/README.md).
