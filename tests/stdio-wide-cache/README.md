# Wide FILE cache length and cursor projection

The real cache path selects its four-byte window with
`cache_window`, prioritizing pushback before unread raw bytes.
`cache_commit` accepts the existing decoder widths, consumes pushback
first, and yields the exact successor bounded by the raw read end.
An absent result leaves the fast path without committing either
cursor; the existing fallback and incomplete-trial `EILSEQ` behavior
remain in the caller. The decoder itself, caller-owned FILE (including
locking and live storage), and raw copy are not proved.

Run `bash tests/stdio-wide-cache/check.sh COMPILED_TARGET [PRIOR_TARGET]`
with the normal pinned tools/reference. The same C object links into
each provider, with no dynamic host C runtime. Anonymous guarded caller
buffers, 9–15 bytes, use synthetic C and C.UTF-8 data with positions and
errno captured for two-, three- and four-byte sequences, refill,
pushback, invalid/truncated tails, and fgetws. All 2,496 candidate
records match the qualified velc prior. The fixed musl reference
has 74 existing errno-only differences on this expanded fixture;
these are retained, not counted as matches. The optional prior target
runs the prior provider and compares its raw output byte for byte.

Run `bash tests/stdio-wide-cache/negative.sh` to verify that replacing
the exact advance with a still-bounded zero advance fails the live
postcondition before producing an object.
