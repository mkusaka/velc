# Check the Arm litmus with upstream herd7

**Context.** The Python model tests M8 with a deliberately small subset of
Arm. We want different model code to check the same outcomes and to match
representative opcode families against a real release build.

**Trial.** herdtools7 7.59, commit `6a13e0317dd86e475fbda7ace20e49509e2060c3`,
SHA-256 in `verification/weak/herd.sh`. Its INSTALL.md supports a source
build with OCaml, Dune, Menhir, Zarith and Logs. Only `herd7` is built.
The tool is CeCILL-B; its Arm model files carry Arm's BSD licence.
The checker runs the pinned, unmodified `aarch64.cat` from that release.

**Scope.** The named cases in `litmus.py` use one to three threads and at
most three operations in a thread before expansion. The generator derives
predicates from the Python scenarios, not from Python's verdict about which
executions Arm allows. An exchange is one successful exclusive pair. Futex
compares are barrier-and-load fragments, not a Linux wait queue. The tool
does not run the generated families from Python, failed STXR, the compiler
optimizations leading to the code, or the complete library.

**Evidence.** Actions `52849272297` and `52849817069` exposed a driver
error: the CAT's register predicates need X names even for W instructions.
The corrected driver passed 36 cases on x86-64 (`52850886022`, build
60.49 s at four build jobs, simulator 8.87 s) and 44 on AArch64
(`52850342244`, build 310.76 s, simulator and probe 34.68 s).
No shipped defect found. Making ST(L)XR non-releasing, replacing CASL by
CAS and SWPA by SWP each permits an old payload. LDAPR permits store
buffering where the emitted LDAR does not.

**Decision.** Keep the independent Arm model, but transfer the eight small
litmus files from native AArch64 preparation to an existing x86-64 test job.
The cold native tool build exceeded five minutes, while native disassembly
and the feature probe do not warrant a tool build. The production inputs
are the LDAXR/STLXR pair on one address from `sem_post` and the LDAR in
`__pthread_once`, with registers normalized and only the successful path
replayed. CAS/CASL, SWPA and LDAPR are from a separate Rust lowering probe
with LSE and RCpc enabled; these are not asserted to ship. No check code
is linked into a shipped object.

**Revisit if** a shipped profile enables LSE or RCpc, a lowerer changes a
selected instruction, or modelling kernel queue behaviour rather than a
compare fragment becomes necessary.
