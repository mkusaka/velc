# Reproduce S89

The two original checks used separate fresh materializations of the frozen
source: a checkout and a Git archive with an independent index. Both
uninterrupted make check applications invocations exited 0 with all 547
ordered commands present. Both passed the checked-in standard qualifier
from this same source. All five native profiles agree, including compiled
files and the complete Verus verdict/function inventories tracked by the
release comparer. The final evidence seal changed no operative files.
Full compatibility and production readiness remain unproven.

From an unpacked checkout, prepare the pinned references and pinned
toolchain, and select a new output directory with ample scratch space:

    env -u MAKEFLAGS -u MFLAGS -u MAKEFILES -u GNUMAKEFLAGS \
      python3 tools/reproduce_release.py run \
      --archive /path/to/published-source.tar.gz \
      --sha256 PUBLISHED_ARCHIVE_SHA256 \
      --output /path/to/new-replay \
      --refs /path/to/prepared-pinned-references \
      --tools /path/to/prepared-pinned-toolchain

The command extracts two independent trees and runs the normal unmodified
checks, qualifier, and comparator. The qualified originals and the final
archive preflight are distinct: the final evidence archive was unpacked,
checked against its source manifest, and checked against the exact
normalized 547-recipe plan. Two additional full makes starting from the
final, evidence-only archive were not run. See s89-dual-replay.json for
originals, log hashes, and status. The S83 report covers the prior release
and its separate historical reporter incident, not a qualification error
in these S89 originals.
