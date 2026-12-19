# Reproduce S93R

The tested revision is `67a1cb6b86748835e3d593fd70130c0774f16fbe`.
The release commit adds qualification records only: all 2,532 operative
source files, including their executable bits, match the tested revision.

Two physically separate checkouts and build trees on the same managed
x86-64 Linux guest each ran the pinned 595-recipe `make check applications`
plan as one uninterrupted ordinary Make invocation. Both Make invocations,
both independent standard qualifications, and both outer executions
returned 0. A separate comparison checked the five profiles, each with
380 native artifacts and 124 verifier verdict and function inventories.
The old R3a run is not counted: its fixed-musl process-shared barrier
fixture stopped at recipe 457. A controlled fixed-musl schedule showed
the parent could inspect the final serial counter before the child wrote
it. R3b reaps that child before checking the original counters and shared
barrier teardown; the verified runtime and ordered plan were unchanged.

Fixed musl 1.2.6 public ABI accounting: 1,574 of 1,666 static names and
1,566 of 1,650 dynamic names, with 96 distinct missing names. The default
Verus result is 3,455 verified and zero errors for the executable proof
scope; the public-name ledger includes 1,373 names with checked logic
and 202 noted unverified. These are not claims of complete public-function
proof. The SDK has 124 headers, 1,447 declarations, and 5,669 checks;
218 linked layout records agree across the three link styles.

The fixed libc-test default population is 476 runtime roles. Both release
lanes contain 338 matches with zero exits and no diagnostics, 20 matching
reference diagnostics (including actual nonzero statuses), and 118
unclassified roles. These are not a full-suite pass percentage. Static
auxiliary math roles, the next candidate's hidden plural evaluator, and
other standalone diagnostics are not included. No version-wide latency
improvement, full musl ABI, or production readiness is asserted.

The official user reproduction command from a fresh extraction is:

    env -u MAKEFLAGS -u MFLAGS -u MAKEFILES -u GNUMAKEFLAGS \
      python3 tools/reproduce_release.py run \
      --archive /path/to/published-source.tar.gz \
      --sha256 PUBLISHED_ARCHIVE_SHA256 \
      --output /path/to/new-replay \
      --refs /path/to/prepared-pinned-references \
      --tools /path/to/prepared-pinned-toolchain

Prepare the pinned references and tools first and use fresh output with
sufficient disk and RAM. The original sources were built from musl Git
commit 9fa28ece75d8a2191de7c5bb53bed224c5947417. The four musl native
reference files matched the published S91 comparator hashes; the
separately unavailable release tarball's byte identity is not asserted.

The distributed source archive received a distinct extraction, source/mode
and ordered-plan comparison, a boundary check and fresh targeted
process-shared pthread fixtures using the sealed native artifacts. This
distribution-derived preflight is not another pair of complete builds.
