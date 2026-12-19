# Reproduce S91

The first qualification used an uninterrupted ordinary Make invocation
for 565 recipes and passed the standard qualifier. The second used a
fresh independently extracted source tree, the ordinary native matrix,
and separate executions in the same ordered 565-recipe plan. Real
per-recipe return codes, rollback checkpoints and the unchanged
standard qualifier were checked independently. The second lane is not
an uninterrupted Make invocation. Its original recipe 453 returned
1 with an unexpectedly empty output while scratch space was observed
full; the original command did not report its errno. The failed result
was kept. A verified restore to accepted recipe 452, more scratch
space, and a repeat of the exact recipe yielded exit 0, then all
remaining work passed with no altered product or test source.
See s91-segmented-replay.json.

The verified outputs match across all five profiles: 371 compiled
artifacts and 121 verdict/function inventories per profile. The
evidence-only package changes no operative source. Full musl ABI,
full public-function proofs, and production performance are not
claimed. See s91-scope-and-delta.json for the measured scope and S89
baseline.

The final distribution was independently unpacked, checked against its
exact operative source manifest and normalized standard plan, and its
checked-in standard qualifier was replayed against the preserved
qualified native outputs and log. This archive check does not claim
another compilation or a second uninterrupted Make.

To perform two fresh normal runs yourself, prepare the pinned references
and tools, and select a new output with adequate scratch capacity:

    env -u MAKEFLAGS -u MFLAGS -u MAKEFILES -u GNUMAKEFLAGS \
      python3 tools/reproduce_release.py run \
      --archive /path/to/published-source.tar.gz \
      --sha256 PUBLISHED_ARCHIVE_SHA256 \
      --output /path/to/new-replay \
      --refs /path/to/prepared-pinned-references \
      --tools /path/to/prepared-pinned-toolchain
