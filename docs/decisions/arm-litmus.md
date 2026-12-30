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

**Evidence.** First x86-64 trial, public Actions run `52849272297`: apt
setup 19 s, herd build 79.05 s at four build jobs. The simulator invocation
exited 2; the first driver hid its diagnostic behind CalledProcessError.
Subsequent attempts preserve the tool's output on error.

**Decision.** Keep the independent Arm model and finish the checks against
production unit objects and the test-only LSE/RCpc probe. Do not treat the
more powerful target-feature probe as a shipped profile. Check code is not
linked into any shipped object.
