# 0085: Check variadic exec entry adapters at the helper ABI

**2026-12-31 · Adopted**

**Decision.** Use the pinned CI Z3 and a small decoder plus bit-vector
formulas for the shared assembly frame. Read the public entries and the
adapter from the built archive and interpreter; resolve their branches
and helper reference before hashing the four canonical spans. Do not
symbolically execute the argument scanner or Linux exec in this check.

**Evidence and cost.** A local LLVM assembly, split-archive and ELF link
trial matched all four canonical spans on both CPUs. Correct argument
routing and frame queries were UNSAT; wrong overflow, spill and mode
were SAT. Entry index/export and branch controls were also refused. The
fixture checker took under one second per CPU with exploratory Z3 5.5.0.
The production check uses the existing CI bundle and reports wrapper cost.

**Use and limits.** Run `bash tools/lab/run.sh ARCH asm` on a candidate.
The checker assumes the respective entry and helper ABI, including the
helper's preservation of its caller's frame. It checks the assembly
handoff rather than the Rust helper's allocation, sentinel scanning, exec
semantics, unwinding, or kernel effects. Revisit if the helper interface,
architecture ABI or emitted branch layout changes.
