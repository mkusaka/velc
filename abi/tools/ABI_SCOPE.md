# velc ABI comparison: Linux x86_64, musl v1.2.6

Build and install the exact tag in a separate prefix, retaining configure arguments and the compiler version used for libc. Then:

    ./snapshot_reference.sh /path/to/musl /path/to/musl-prefix baseline
    ./abi_surface.py manifest --label "velc <candidate revision>" --static /path/to/velc/libc.a --dynamic /path/to/velc/libc.so > velc.json
    ./abi_surface.py compare baseline/symbols.json velc.json
    ./test_fixture.sh

Omit an unsupported candidate artifact rather than substituting musl's file; a full reference comparison will mark it missing and exit 1. A static-only reference is a distinctly labeled partial check. Optional --allow-extra still reports extra exports. Exit 0 only means the configured symbol check passed, exit 1 means differences and exit 2 means invalid input or tooling failure.

The snapshot checks the upstream tag and peeled commit, tracked-source cleanliness, and version text. It hashes supplied artifacts; this alone does not prove how they were built. Retain build and runtime provenance separately.

| Surface | Implemented check | Not established by that check |
|---|---|---|
| ELF identity | ELF class/endian/machine; real archive of relocatables and shared ELF | Runtime kernel behavior and target build settings |
| Static name census | Visible defined GLOBAL/WEAK/UNIQUE, ELF kind, visibility, absolute/common status, object/TLS sizes | Archive ordering, hidden globals, startup CRT/link scripts, typed declarations, aliasing and real link resolution |
| Shared name census | Dynsym names including versions, kind/binding/visibility, data/TLS sizes, SONAME and NEEDED | Interpreter path and deployment, TLS relocations, version graph, constructor order, dlopen/dlsym behavior |
| Header layouts | 109 selected constants, struct offsets, sizes and alignments | All headers and feature-macro profiles, C++ linkage, bitfields, varargs, calling conventions |
| Static entry point | Reference probe lacks PT_INTERP and runs | Candidate behavior, candidate symbol binding, standalone production workloads |
| Dynamic entry point | Reference probe has PT_INTERP and runs with targeted loader | Installed interpreter deployment and replacement of actual third-party dynamically linked binaries |
| Runtime behavior | Separate differential and end-to-end suites required | Everything not exercised, including cancellation, signals, locale, errno, DNS, allocator and threading |
| Formal guarantees | Separate verifier reports linked to production artifacts required | Compiler/linker/OS correctness and precondition-free C calls |
| Performance | Separate target-side native benchmarking required | Performance on unmeasured functions, inputs and CPUs |

Run layout_probe.c using actual candidate headers and linking against actual candidate artifacts in both modes; verify binding and compare emitted TSVs to the corresponding reference. Include a candidate-absent negative control so silently linking another libc cannot pass. The snapshot runs the reference shared object as loader without modifying the host interpreter symlink.

Function text sizes are intentionally not compared. Document the exact scope tested; observing identical symbol lists does not imply strict ABI or behavior equivalence.

### Shared-library public symbol identity

The additional co-address report compares pairwise equivalence within each
library, not numeric addresses across builds: for common section-backed exports
of the same ELF kind, two names name the same section and address in pinned musl
or they do not. It reports both split reference pairs and extra pairs joined by
the candidate. All splits, including intentionally unlocked stdio members,
are visible, reviewed against an exact exception list, and do not count as
matches. Additional joins may reflect compiler function folding; co-location
does not establish that either symbol was written as a source alias. Neither
pair count certifies function semantics. Missing exports remain in the separate
name census; a missing name cannot earn co-address credit. The strict full ABI
gate rejects differing equivalence partitions. Archive selection and behavior
still require the targeted actual C link/run gates.

Both the remaining splits and the additional candidate pairs are now exact
reviewed sets, not ceilings. Removing an accidental merge requires reviewing
and deleting its old exception; it then cannot recur without a failed gate.
Separate typed entries for the integer parser removed 31 of 69 candidate-only
pairs on the pinned x86-64 toolchain while preserving musl's original weak
aliases and shared parsing implementation.

The selected reference-required constant list is independent of candidate
macro enumeration. Its four entries come from a bounded notice of the
pinned Sortix declaration corpus and are checked against the pinned musl
SDK in the owning header, under C/C++ and GNU/XOPEN profiles. The native
cancellation operation surface is unchanged by its two mode constants;
the `tmpnam` size/count macros do not imply an implementation of the
obsolete temporary-name entry points.
