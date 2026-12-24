# Reproduce S92R

S92R extends the verified Linux x86_64 musl 1.2.6 subset. The tested
revision is 18ed24cb5b6909c397f024038662ab5848196f4d. The source release
is an evidence-only child: every one of the 2,489 operative files and
its executable bit are identical to the frozen tested source.

Two new, physically separate checkouts and output trees on one
managed Linux host used the same pinned source, tools, references and
ordered 576-recipe plan for `make check applications`. The first was
materialized from its Git bundle and the second from an independently
extracted source archive. Each ran all 576 actual commands with return
code 0, then passed the standard qualifier with actual return code 0.
Both are segmented runs with verified continuation records, not
uninterrupted Make invocations or runs on independent hosts. The final
comparison passed: 380 native artifacts and 124 normalized verifier
verdict and function inventories per profile across all five profiles,
plus the ABI, SDK, common-symbol and static streaming results. The
`S1` and `S2` keys in s92r-dual-segmented-replay.json identify the
two successful lanes, not the earlier stopped trials.

Earlier attempts are not counted. An older ordinary run failed because
its host Python rejected the intentionally empty argv[0] before the
fixture executable could run. One subsequent ordinary run was
interrupted without a terminal process result. An earlier segmented
run recorded 576 zero recipe exits but its checker returned 1: three
expected verifier rejections were mistaken for unexpected compiler
diagnostics. The tested revision accepts only the exact verified
transcript at that recipe, including status 1 and no object for each
mutation. Other diagnostics still reject; the corrective run did not
change any runtime source. The old outcomes were retained separately.

checkpoint.json, check.txt, proof-ledger.json, the SDK and selected
reports copied for this release are the first successful lane's
records. s92r-dual-segmented-replay.json separately records the second
lane and final comparison. Earlier named release and benchmark
evidence remains historical. No S92R performance measurement, complete
musl ABI, globally proven public functions, or production readiness
is claimed. See s92r-scope-and-delta.json.

For two fresh ordinary runs, use the unchanged replay utility from
an extracted copy of this release and a new output directory with
sufficient scratch space. Prepare the pinned tools and references
before invoking it:

    env -u MAKEFLAGS -u MFLAGS -u MAKEFILES -u GNUMAKEFLAGS \
      python3 tools/reproduce_release.py run \
      --archive /path/to/published-source.tar.gz \
      --sha256 PUBLISHED_ARCHIVE_SHA256 \
      --output /path/to/new-replay \
      --refs /path/to/prepared-pinned-references \
      --tools /path/to/prepared-pinned-toolchain

This is the standard user reproduction command. The evidence-only
delivery archive received an independent unpack, operative-source and
mode comparison, normalized plan check, standard boundary check, and
a fresh targeted verifier-negative/checker run. It did not receive a
third and fourth full execution. The reference was prepared from the
fixed musl Git commit 9fa28ece75d8a2191de7c5bb53bed224c5947417 after
the separately pinned release tarball could not be downloaded. The
reference libc.a, libc.so, Scrt1.o and crt1.o matched the published S91
comparator bytes; tarball identity is not asserted.
