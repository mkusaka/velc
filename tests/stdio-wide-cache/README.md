# Wide input from the stream buffer

`decoder_width` turns a decoder result for a window of buffered bytes
into the number of bytes that the character takes; a null character
takes one. The decoder itself, the FILE (including locking and live
storage), and raw copies are not proved.

Run `bash tests/stdio-wide-cache/check.sh COMPILED_TARGET [PRIOR_TARGET]`
with the normal pinned tools/reference. The same C object links into
each provider, with no dynamic host C runtime. Anonymous guarded caller
buffers, 9–15 bytes, use synthetic C and C.UTF-8 data with positions and
errno captured for two-, three- and four-byte sequences, refill,
pushback, invalid/truncated tails, and fgetws. All 2,496 candidate
records must equal those of the fixed musl reference. The optional prior target
runs the prior provider and compares its raw output byte for byte.

`verification/mutants.py` rejects a zero width for the null character.
