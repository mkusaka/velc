# 0059: Check the Arm litmus with upstream herd7

**2026-12-31 · Adopted**

**Context.** The Python model tests M8 with a deliberately small subset of
Arm. We want different model code to check the same outcomes and to match
representative opcode families against a real release build.

**Trial.** herdtools7 7.59, commit `6a13e0317dd86e475fbda7ace20e49509e2060c3`,
SHA-256 in `verification/weak/herd.sh`. Its INSTALL.md supports a source
build with OCaml, Dune, Menhir, Zarith and Logs. Only `herd7` is built.
The distribution defaults to CeCILL-B. The primary `aarch64.cat` carries
Arm's BSD-3-Clause header; not all of its includes use that licence.
The checker unpacks a fresh verified archive and uses that model from a
clean directory, so stale sources and working-directory CATs cannot shadow it.

**Scope.** The named cases in `litmus.py` use one to three threads and at
most three operations in a thread before expansion. The generator derives
predicates from the Python scenarios, not from Python's verdict about which
executions Arm allows. An exchange is one successful exclusive pair. Futex
compares are barrier-and-load fragments, not a Linux wait queue. The tool
does not run the generated families from Python, failed STXR, the compiler
optimizations leading to the code, or the complete library.

**Evidence.** Actions `52849272297` and `52849817069` exposed a driver
error: herd litmus states need X register names even for W instructions.
The corrected driver passed 36 cases on x86-64 (`52850886022`, build
60.49 s at four build jobs, simulator 8.87 s) and 44 on AArch64
(`52850342244`, build 310.76 s, simulator and probe 34.68 s). Split run
`52852872327` took 15 s to produce the fragments (including unit builds)
and 116 s for apt, the host tool build and simulation.
No shipped defect found. Replacing STLXR by STXR, CASL by
CAS and SWPA by SWP each permits an old payload. LDAPR permits store
buffering where the emitted LDAR does not.

**Decision.** Keep the independent Arm model in one required x86-64 job.
The native 7.59 build exceeded five minutes and its upstream release has
no binary asset. ARM emits the eight fragments after the SDK upload and
publishes an attempt-specific artifact. Herd waits for ARM preparation and
requires a successful upload's artifact ID. Neither x86-64 shards nor SDK
consumers depend on herd or the fragments. The final gate requires herd
for full checks and expects it to be skipped for prose or a prior full pass. The production inputs
are the LDAXR/STLXR pair on one address from `sem_post` and the LDAR in
`__pthread_once`, normalized into synthetic litmus fragments for the
successful exclusive and the acquire load. CAS/CASL, SWPA and LDAPR are from a separate Rust lowering probe
with LSE and RCpc enabled; these are not asserted to ship. No check code
is linked into a shipped object.

**Revisit if** a shipped profile enables LSE or RCpc, a lowerer changes a
selected instruction, or modelling kernel queue behaviour rather than a
compare fragment becomes necessary.
