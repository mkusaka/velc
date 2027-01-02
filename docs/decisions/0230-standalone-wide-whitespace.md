# 0230: Keep the wide whitespace predicate independent of the packed table

**2027-01-02 · Adopted**

`wcstod` calls `iswspace`, which retains the full x86-64
wide classification and case table (15,836 read-only bytes in the
LAND 126 survey). Implement the 21 whitespace points without a runtime
lookup. Keep the public call, locale forwards, weak aliases and exact
`class_answer(c, 10)` contract. Generic classification and case mapping
still use their existing table and proofs.

**Proof.** Extend the existing chunk certificate on the packed rows:
whitespace rows lie within a whitespace span; all other rows are
disjoint from every span. Separate row selection, table interpretation
and the interval-to-point argument. No table values, trust allowances
or solver budgets change. The wrong executable version substitutes
U+0084 for U+0085; its own result contract must refuse it.

**Trials not adopted.** Explicit conjunctions passed the x86 native
all-code-point matrix but failed Clippy's range lint (53219236578).
Range patterns fixed the lint; a single projection proof exhausted the
default solver limit (53220036437). Splitting it exposed the missing
connection to the spec's chosen row (53220547386). Use a shared ghost
index and prove the equality explicitly; all 115 x86 obligations passed
without a higher limit (53221414594). The first Arm harness lacked the
reference's binary128 helpers (53219539406); with libgcc the comparison
passed and the old call inventory was correctly refused (53220547817).
Two Unicode-prefix wide scanner timing witnesses failed on the base
(53219763443, 53220549582); use ASCII whitespace for the scanner and
keep Unicode cases in the predicate and wide text conversion. The next
harness rejected its own stale case count (53221414907); require the
actual nine case names for all four providers.

**Measurements.** `wcstod` loses 15,908/15,912 file-backed bytes on x86
(53220117303) and 15,880/15,880 on Arm (53220547817). No other survey
link changed on either target. Both all-code-point runtime matrices
matched pinned musl for C and C.UTF-8 under static and owned PIE.
In x86 paired timings (53221801114), all nine cases improved in both
layouts: ASCII `iswspace` was 0.180/0.182 of base, the Unicode-prefix
`wcstod` 0.697/0.684, and ASCII-prefix `swscanf` 0.665/0.666. The only
x86 objects changed were `wctype.o` and its matching rustc object;
1,649 public ABI records and co-address classes matched. Both live
wrong versions were refused (53221499002). The verified build retained
its 1,657-name coverage ledger and refused the missing-anchor control
(53222294373). All six public target/alias verdicts are unchanged.
Arm proof passed (53221414163); only `wctype.o` changed and 1,648 ABI and
co-address records matched (53222221968). Nine-case paired Arm timing
found one outlier: alternate plain `wcstod` rose 5.3% (paired +7.0 ns,
A/A Q3 1.002); Unicode-prefix `wcstod` improved to 0.739/0.736 of base.
The repeat (53223139673) found plain ratios 1.008/1.022 (paired
+0.992/+2.842 ns), neither beyond both 5% and 1 ns; the Unicode row
remained 0.739/0.735. Keep the single range match. The separate
ASCII-first fallback (53223238393) was not needed or used as evidence.
