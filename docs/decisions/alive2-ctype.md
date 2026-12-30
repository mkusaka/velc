# Keep Alive2 for small LLVM-only refinements

Verus does not check LLVM optimization. We ran Alive2 v23.0 (MIT) with LLVM
23.1.8 (Apache-2.0 with LLVM exceptions) against the LLVM IR emitted by rustc
1.100.1 on Linux AArch64. The tool source and LLVM packages are hash-checked;
Ubuntu supplied the remaining tool dependencies, including Z3.

First, `-O0` versus `-O3` was rejected on `isdigit`: the latter IR required
`noundef` on its argument but the former did not. This is a different IR
interface, not a difference on defined C `int` arguments. The retry held
rustc's optimization level fixed at 3 and disabled only the LLVM passes in the
source IR. It extracted each function separately and required one verified
refinement and no failures or tool errors.

The retry verified all three loop-free `i32` functions (`isdigit`, `tolower`,
`toupper`); no loop bound or input sample is involved. The wrong version dropped
57 from the digit range. Alive2 rejected it with a value mismatch at 57. The
AArch64 runner spent 119 seconds downloading and building the tool and about
one second compiling the IR and running the four comparisons. The build used
four workers. No discrepancy in the unchanged library was found.

Keep the trial on demand (`bash verification/alive2-arm.sh VERUS_DIR SCRATCH`).
This checks LLVM refinement of the three selected bodies, not MIR optimization,
linking, final assembly or x86-64. Do not use it to certify the CPU-specific
memory and string paths against portable Rust: at this pin `InlineAsm` becomes
an opaque `FnCall` named by the asm string and constraints, not a model of the
instructions. A succeeding query for identical opaque calls would not check
what they do; a mismatch against portable code would not by itself be a bug.
Revisit with independently checked instruction semantics, including the
page-readable overreads allowed by I16, or with an IR-only path.

Evidence: run 52850042727 (interface mismatch); run 52851182504 at
`81b7295f0c62d1b6b4c962054b6d1c3089514a4b3d4ed6bee0b57402b0c58f6d`
(three refinements and the negative control).
