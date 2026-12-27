# Helpers for development on a Mac

These scripts drive a Linux AArch64 virtual machine (Lima) from the working
tree on the host. They are not part of a release check: `tools/aarch64/check.sh`
and `make check` are. Nothing here changes the working tree.

Settings: `VELC_VM`, the name of the machine (default `velc-arm64`), and
`VELC_LAB`, its work directory (default `w` in the home directory there). The
work directory needs

- `ref`, made by `tools/aarch64/refs.sh`,
- `verus`, a link to the directory with `verus`, `z3` and `libvstd.rlib`,
- for x86-64, `x86/base`: a tree in which `make bootstrap` and `make refs` ran
  in the container.

| script | purpose |
|---|---|
| `push.sh NAME` | copy the working tree, committed or not, to `VELC_LAB/NAME` |
| `unit.sh "UNITS" [COMMAND]` | verify and rebuild some units, make the SDK, then run COMMAND with `$MUSL` and `$SDK` set |
| `candidate.sh [GROUP...]` | run `tools/aarch64/check.sh` on the last commit in a directory of its own |
| `stack.sh [COUNT]` | stack use of library functions, musl beside velc (`stack.c`) |
| `frames.py OBJECT...` | the largest stack frames in objects |
| `x86-run.sh DIR COMMAND` | run a command in the x86-64 container (`Dockerfile`), in `x86/DIR` |
| `x86-quick.sh [MODE]` | build the last commit for x86-64 **without proofs**, to run its tests |
| `ci-x86.sh COMMAND...` | run a command in the same container on an x86-64 machine, as the CI does |
| `work.sh TASK [NAME...]` | one part of the checks on the processor of this machine; `.github/workflows/work.yml` runs it for branches `work/NAME` |
| `commands.py TREE OUT JOBS [REGEX]` | run every command of `make check` by itself and keep the results as JSON; the CI runs it in shards |

The x86-64 container runs under Rosetta on Apple silicon. It has no seccomp, so
tests that filter system calls fail there with musl too, and some results of
x87 and DAZ differ from a real processor. A quick build has no proof reports and
therefore fails the packaging tests. Neither is evidence for a release.
