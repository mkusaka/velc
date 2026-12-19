# Reproduce the S83 distribution

This distribution changes only the checkpoint observer and its review hash
relative to the fully exercised product tree. Both original makes had actual
exit 0 and the same 540 ordered commands. The original qualification observer
misclassified one expected VM-lock proof mutation; both original observer
passes returned 1. The restricted replacement observer returned 0 for both
original completed runs. These outcomes are recorded separately.

The distribution itself was compiled fresh across all five release profiles.
The native artifact comparison and Verus verdict/function comparison matched
the originally tested build. The three SDK packaging gates and the native ELF audit ran on the
distribution build. The five new SDK receipts differ only in the declared
review hash, not in headers, runtimes, or proof-ledger inputs. The distribution
was also qualified using its own checked-in standard observer, its freshly
compiled products, and the exact raw log and generated test data from the
independent full run. A third complete make and a new pair of complete makes
starting from this final archive were not executed.

## Standard replay of the corrected distribution

From an unpacked checkout of this distribution, with the pinned toolchain
and reference directories prepared, run the existing standard command:

    env -u MAKEFLAGS -u MFLAGS -u MAKEFILES -u GNUMAKEFLAGS \
      python3 tools/reproduce_release.py run \
      --archive /path/to/published-source.tar.gz \
      --sha256 PUBLISHED_ARCHIVE_SHA256 \
      --output /path/to/new-comparison-directory \
      --refs /path/to/prepared-pinned-references \
      --tools /path/to/prepared-pinned-toolchain

The output path must not exist. This procedure extracts two independent trees,
runs the full checks and applications with the standard qualifier, and
compares their actual artifacts. To retain a single raw log first, run
make check applications in a clean tree, check its real exit status, then
source tools/env.sh and run python3 tools/checkpoint.py on that raw log.

## Reproduce the old observer failure separately

In a throwaway copy only, restore the two old files with:
    git apply -R evidence/s83-distribution-reporter-and-pin.patch

Run the same make check applications, preserving its log and exit status.
Under that original observer, the completed make can succeed while the
separate qualification command rejects the expected postcondition diagnostic
from tests/vmlock-all/negative.sh. That negative test really rejects the
mutated syscall number and emits no object. The expected diagnostic, raw
log hashes, and five rejected overbroad-filter controls are recorded in
s83-vmlock-proof-receipt.json. Never treat that original observer's exit 1
as a full make failure or as a successful qualification.

See reporter-provenance.json for the exact original source, original logs,
reporter correction, and evidence-only source seal.
