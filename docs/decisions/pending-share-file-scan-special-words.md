# Keep the FILE scanner's special-word reads inline

**2027-01-02 · Trial, not adopted**

The [all-source trial](pending-share-all-scan-special-words.md) hurt string
scanning. Specialize the same loop only for the buffered FILE source:
keep strings on the inline path and share a cold slice loop for `inf`
and `nan` in FILE input. Test the actual buffered special words, not
only ordinary decimal or `%n` count controls.

Native x86-64 run `53229485808`: `fscanf` saved 1,048/1,056 bytes and
`sscanf` saved 64/64, default/alternate, with identical standalone
`strtod` and `strtold` executables. But FILE infinity's paired median
rose 5.39%/9.25%, and alternate FILE NaN rose 7.21%; all are over 1 ns
and outside byte-identical A/A. Alternate string NaN also rose 5.34%.
Local Arm Verus checked 129 scan items and its object matched rustc;
that does not override the x86 timing refusal.

Keep the inline reads. A single less common path is still part of the
speed gate. A new variant would need to eliminate the duplicate bytes
without adding a call to these scans or shifting string timing past
A/A and both limits. No source changes to the scanner ship here.
