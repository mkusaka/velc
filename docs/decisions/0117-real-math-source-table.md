# 0117: Keep one table of the sources behind the real-math certificates

**2026-12-31 · Adopted**

**2026-12-31 · Adopted**

The certificates in `verification/real-math` pin the library sources that they
model. Three scripts held 13 hashes for ten files, so a change to
one file needed the same new hash in up to three places. A stale copy failed
only in the AArch64 `numbers` job, after the tools and the library were built.

**Decision.** Keep one hash per file in `sources.py`. Each certificate names the
files that it reads and gets their text only through `reviewed()`, which refuses
another content. Run directly, the module compares every row in under a second,
needs neither Gappa nor a build, and must refuse a changed copy of each file.
`tools/build.sh` runs it beside the other source checks at its start, so the
x86-64 `verify` job stops there. The quick build of work in progress leaves it
out, as it does the review pins. The certificates still check the files that
they read, in the job where they ran before.

**Trial.** The analytic and Lanczos certificates gave the same bounds and
refusals as before the change. A new hash for one file in its old place could
leave the others stale; now there is no second place.

**Drawback.** One new hash now speaks for all certificates that read the file.
Before, the hash of the gamma source in the Lanczos certificate had to be
renewed by itself. The hashes of the operation graphs (`MODEL_SHA256`, `DAG`)
stay with their certificates, and the review of a new hash must cover each
reader. Return to separate hashes if a reader is missed in such a review.

**Limits.** The check says that the files are the reviewed ones, not that the
hand-translated models match them. Certificates that take a path as argument
(`powf`, `tanf`, `exp2`, `csqrt`) read the source itself and have no row.
