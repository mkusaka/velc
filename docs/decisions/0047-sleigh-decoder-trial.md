# 0047: Trial: SLEIGH as a second decoder

**2026-12-31 · Trial not adopted**

The handwritten decoders check small byte ranges with precise contracts. A
second decoder could catch mistakes in their interpretation, and a lifter may
save work once many functions use the same instructions. It must not become
part of the library or silently stand in for instruction semantics it lacks.

Tried [pypcode v4.1.0](https://github.com/angr/pypcode/tree/v4.1.0) at
`d44b97c9ce05de89ebeee6be4966938515af1b21`, reading the guide at that tag.
The wheel documents BSD-2-Clause for pypcode unless stated otherwise and
Apache-2.0 for Ghidra/SLEIGH and its processor definitions. Its complete
published `License-Expression` is `BSD-2-Clause AND Apache-2.0 AND Zlib`.
The local CPython 3.12 arm64 wheel was checked
against published SHA-256
`530de26bdfd25b6d6981bf54a586a0483108ded04edd552a173dcbaa98099457`.
No source build or additional Python packages were needed.

With `Context.translate` using `x86:LE:64:default` and `AARCH64:LE:64:v8A`,
both restorer sequences produced three instruction boundaries. They also
lifted the right full-width constants: RAX 15, X8 139. A wrong number changed
the lifted values to 14 and 138, and an equality check against the Linux
numbers refused both. One process per target took 0.22 and 0.16 seconds,
including startup (architecture context creation took 0.058 and 0.081 s).
The 29 instructions of the emitted x86-64 `strlen` from work run
[52848999125](https://github.com/mkusaka/velc/actions/runs/52848999125) took
0.001 s to lift after initialization and produced 496 p-code operations.
The restorer artifact bytes are pinned in `c51ef27ba9a53183f6b738c37c8f08eb53577891faca600430feb53c1f7e63c4`.

**Decision:** useful as an independent instruction decoder, but do not require
pypcode in release CI yet. A fast lift, even one whose constants agree, is not
symbolic execution. Syscalls and traps use SLEIGH user operations, and the
`strlen` lift needs explicit modeling of overlapping register slices,
branches within a machine instruction, undefined flags and memory events.
The wheel is about 15 MB for either Linux target. Keep the small SMT models as
the release gate while evaluating a fail-closed p-code evaluator separately.
Revisit when it can check a complete contract with negative controls on both
architectures, or when a second decoder catches a concrete model error. This
trial did not run in CI and is not evidence for the p-code evaluator.
