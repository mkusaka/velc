# 0045: Model the x86-64 comparison masks at the assembly boundary

**2026-12-31 · Adopted**

## Context

The trusted `odd16` and `ymm_masks` bodies in `velc-mem` call explicit SSE2
and AVX2 assembly, not a Rust intrinsic that Kani can lower. Do not ignore
reachable assembly to get a passing harness.

## Trial

Execute the exact Verus-annotated Rust wrappers in Kani 0.69.0. Model only
`raw::odd16` (one unaligned 16-byte load for each operand) and
`raw::ymm_same64` (two unaligned 32-byte loads for each operand, four in all),
byte equality and mask extraction. Match each model to the full assembly routine (including
operand constraints) by digest. Bind contract projections separately.
Kani's stub pass panicked at `TerminatorKind::InlineAsm` in run 52852960162.
Use the same models as replacements in the staged raw file instead, never
in the shipped source.

The 16- and 64-byte reads use respectively 18- and 66-byte arrays and all
three legal offsets, 0–2. Every byte is symbolic. The ranges are from
separate arrays or the same array at the same address; no other overlap
is covered. Every bit is checked. Unwind limits: 17 and 33. A flipped SSE2
bit and swapped AVX2 halves must fail their named contract assertions.

Also compare each model with the original instructions on a native x86-64
runner for every pair of bytes in each single lane, with other lanes equal.
A wrong model flips bit zero and must fail on both instruction sets when
run natively. Always run the SSE2 and symbolic checks. Run the native AVX2
pair only if CPUID and XCR0 pass the same CPU/OS gate as the library; if
not, log that the pair was not run. A skip does not supply AVX2 evidence.

## What this can establish

The symbolic run checks Rust wrapper offsets and all bits under the
specified memory model. The independent native test can catch mistakes in
the model or assembly, but does not enumerate joint vectors, all pointer
relationships, CPUs or register states. Code generation and the CPU feature
probe are not checked by the stubs. AVX-512 and other assembly leaves are
not included in this trial.

## Evidence

Run 52853736647 at `9a4cdad4` passed on both targets in 4m 38s wall time.
The x86-64 job passed both modeled Kani checks, refused both wrong wrappers,
and compared the models with the native SSE2 and AVX2 paths. It also refused
the wrong model for each path. No shipped source was changed.
Run 52856010958 at `9a5daadc` passed with the capability gate in place;
its x86-64 runner had usable AVX2, so both native pairs ran. The absence
path was read from the gate and was not exercised on hardware.
