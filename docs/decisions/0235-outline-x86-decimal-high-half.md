# 0235: Do not outline the shared x86 decimal high-half product

**2027-01-02 · Trial, not adopted**

`scaled::high_half` is inlined into the binary32/64 normal path and
binary80 cut candidate. Try one out-of-line body on x86-64 with identical
arithmetic, factors, callers and contracts. Keep the Arm inlining policy.

On native LAND 127 (`92d7ab43`), paired run `53226909202` removed 400
executable bytes and added 72 unwind bytes in each `fscanf` and `sscanf`
link, in both layouts. Neither initialized writable data nor BSS changed.
The standalone `strtod` links grew 184 bytes and `strtold` grew 72 bytes,
in each layout: sharing the body does not save a copy in either link.

The measured twenty call cohorts per layout did not exceed both a 5%
and a 1 ns median loss after comparison with byte-identical A/A.
This is a size refusal, not a timing refusal. Keep the inline body rather
than enlarge the already oversized single-width programs for 328 bytes
per scanner link. Revisit if the call boundary can keep the scanner
saving without that single-width cost. No proof or runtime change ships.
