# 0040: Keep Alive2 for small LLVM-only refinements

**2026-12-31 · Adopted**

Verus does not check LLVM optimization. We ran Alive2 v23.0 (MIT) with LLVM
23.1.8 (Apache-2.0 with LLVM exceptions) against the LLVM IR emitted by rustc
1.100.1 on Linux AArch64. The tool source and LLVM packages are hash-checked;
Ubuntu supplied the remaining tool dependencies, including Z3.

First, `-O0` versus `-O3` was rejected on `isdigit`: the latter IR required
`noundef` on its argument but the former did not. This is a different IR
interface, not a difference on defined C `int` arguments. The retry held
rustc's optimization level fixed at 3 and disabled only the LLVM passes in the
source IR. That standalone experiment verified the three loop-free `i32`
functions (`isdigit`, `tolower`, `toupper`). The wrong digit cutoff failed at 57.
The AArch64 runner spent 119 seconds downloading and building the tool on four
workers and about one second compiling the standalone IR and running the checks.

The production check captures the `tools/aarch64/build.py` core rustc invocation,
including sealed imports and all flags, substituting only IR for object emission
and disabling LLVM passes on the source side. Both IR files come from `velc-ffi`.
The pinned validator is built from the checked archive in a fresh directory.
The check extracts the functions, requires distinct IR, and verifies the three
refinements as before. It changes the optimized `isdigit` predicate in the wrong
file and requires a value mismatch at 57, not an unsupported instruction or a
solver timeout. Production run 52852993777 passed: 100 seconds for tool setup
with four build workers, 58 seconds for sealed imports and IR capture, and less
than one second for validation. No input sample or loop bound is involved, and
no discrepancy in the unchanged library was found.

Keep the trial on demand (`bash verification/alive2-arm.sh VERUS_DIR SCRATCH`).
This checks LLVM refinement of the three selected bodies, not MIR optimization,
linking, final assembly or x86-64. Do not use it to certify the CPU-specific
memory and string paths against portable Rust: at this pin `InlineAsm` becomes
an opaque `FnCall` named by the asm string and constraints, not a model of the
instructions. A succeeding query for identical opaque calls would not check
what they do; a mismatch against portable code would not by itself be a bug.
Revisit with independently checked instruction semantics, including the
page-readable overreads allowed by I16, or with an IR-only path.

Evidence: run 52850042727 (interface mismatch), run 52851182504 (standalone
three refinements and negative control), and run 52852993777 at
`19d405b6bd3d5379d172aa7310b2b3ece2e8d0d81a44a8295d2871fd8d8a3cf3`
(production core plus the negative control).
