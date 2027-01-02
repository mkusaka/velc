# Try plane-local endpoints for the wide-character table

**2027-01-02 · Trial in progress**

Every Unicode plane already ends at an interval boundary in the pinned
musl oracle. Keep the same 3,179 rows. Store their low 16-bit endpoints,
one byte per property selector, and 18 plane offsets, instead of 3,179
32-bit endpoint words in running code. This projects 3,143 fewer value
bytes before linking. The original words remain a proof and const-check
reference, not a second intended runtime table.

Scope the two-bound search to the input plane. Return the original full
row and read the palette only on a hit. Keep public contracts, alias
behavior, range and invalid descriptor handling. Const and Verus checks
relate compact endpoints and selectors to the original words. Retain
the partition, wrong interval, wrong selector and swapped case controls;
add a wrong plane base. All 1,114,112 points mapped to the exact original
row in the host model, and a wrong start failed at U+10000. This model is
not evidence about executing code. Check both native layouts for actual
savings and paired classification, case, fnmatch and regex timings.

The first x86-64 verification job (53289441994) stopped before proof
because the old `Properties` alias was unused after erasure. Inline
its tuple in the two specifications that still use it. The revised
x86-64 pair 53290355537 passed the pinned Unicode, static/owned PIE and
449 shipped corpus checks, then failed 28 of 44 joint timing rows. Both
regex layouts saved 3,088 B (read-only −3,120 B including unwind +16 B;
text +32 B; no data or BSS change). Largest losses were default backref
+53.81%/+60.261 ns, default UTF-8 class +30.02%/+70.254 ns, and direct
wide-alpha up to +39.63%/+3.226 ns. Eliminate reattaching the plane
base on each comparison; restore the full bounds only on a hit. The
revised verification job (53290347517) found a ghost index typed as
`usize` although proof subtraction returns `int`; use an integer index
in the lemma. Comparing local bounds (53291650765) saved 3,080 B per
layout and removed the tag, nested and back-reference losses, but still
failed 18 joint rows: Unicode class (4), alphabetic (4), lower (4),
upper (4), and fnmatch (2). Worst direct alphabetic +30.38%/+3.275 ns;
worst Unicode class +13.76%/+42.324 ns. Full Unicode and saved corpus
still passed. Latin-1 ends at row 31, so a checked 256-byte direct row
index can avoid searching for those common points. Check every one
against the original bounds; a wrong index is distinct at U+0041.
Verification 53291643385 stuck on a narrowing `clip(u16, ...)` in the
chunk evaluator above plane zero. State the exact low-end mask in the
certificate so the evaluator can reduce it without a narrowing cast.
