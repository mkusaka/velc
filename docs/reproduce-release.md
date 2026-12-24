# Reproduce a release from its actual source archive

A zero exit from a feature test is not a full result. On Linux x86-64, prepare the pinned toolchain and reference cache documented in the README. Use an archive you trust and its separately supplied SHA-256. The runner executes the archive's build scripts; the hash identifies a file, not a publisher. Run in a disposable development environment, not on an operational host.

    python3 tools/reproduce_release.py run \
      --archive /path/to/velc-source.tar.gz --sha256 SHA256_HEX \
      --tools /path/to/toolchain --refs /path/to/references \
      --output /path/to/new-empty-run-directory

The output directory must not already exist. It retains two complete build trees and logs; budget several GiB of space. The builds run sequentially. They have separate sources, Git worktrees, targets and artifacts but deliberately share the same compiler, external reference cache and kernel. Prepare dependencies first; this runner is not a network sandbox. A nonzero command stops the run without a success report. An interrupted run is not resumable: preserve its logs and choose a new output directory.

Each tree must pass `make check applications` and the source's checkpoint reporter. The runner independently checks the corresponding `SHA256SUMS`, all compiled files, successful whole-crate verifier verdicts, and the sorted sets of verified function names, for the default, SSE2 and AVX2 profiles. Raw verifier timings and machine-specific build locations are not reproducibility targets. The resulting `reproduction.json` includes the archive ID, source-manifest ID and two separate log digests. This is not a claim of complete ABI compatibility, functional correctness for every input, or equal performance.

To compare two **existing** build directories without attesting how they were built:

    python3 tools/reproduce_release.py compare /path/to/first/velc /path/to/second/velc

The compare command does not designate a release and does not prove that either full test suite ever ran. Test its positive and negative integrity controls with `python3 tests/release-replay/smoke.py`.


The global verifier-negative target binds each compiler invocation to its reviewed
case, actual crate entry, and a scratch source that differs byte-for-byte from
the corresponding tracked source. A receipt requires a real nonzero verifier
proof-error count, not a parse/type error, signal termination, or a stale output
object. Existing checks for the intended diagnostic still run before the receipt
set is published. Checkpoint evidence includes the portable original, modified,
and entry source hashes for every global case. This checks the observed inputs
and failure; it does not itself prove the full transitive dependency graph or
apply to separate per-target negative scripts.

For sources that include the S40+ delimiter-policy gate, a fourth artifact
inventory, `getdelim-musl126`, is required in addition to the three CPU
inventories. It is a stdio behavior profile, not a fourth ISA. Removing it
from either output or changing just one of its objects fails the comparison.
The public runner ignores ambient `VELC_*`, `MUSL_*`, Cargo and linker
overrides; select prepared reference and tool directories with its explicit
arguments. Compiler tools are still obtained from the prepared pins and local
PATH; this is not a claim that the whole operating system is hermetic.


From sources declaring `tests/stdio-alias-policy/full-profile.py` the runner
also requires `stdio-musl126` from both builds. This fifth output inventory
is a second stdio policy, not a fifth ISA. It differs from the named
delimiter-only profile only in its verified stdio member and derived ELF
outputs; the original three ISA inventories are unaffected.

The child make environment also drops inherited Python options (including
`PYTHONOPTIMIZE`, which could otherwise remove assertion-based test checks),
preprocessor overrides and exported shell options/functions. The synthetic
runner confirms inert nondefault caller values do not reach its test recipes.
The tool still expects a trusted host, source archive and prepared toolchains.
