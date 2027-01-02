# Share the inline scanf keyword loop

**2027-01-02 · Adopted for handoff**

The [all-source](pending-share-all-scan-special-words.md) and
[FILE-only](pending-share-file-scan-special-words.md) outline trials
reduced the FILE link but slowed special values. Keep the loop inline.
Select a little-endian keyword once and take its next byte from the low
end of the word. Both words use the same executing loop for each source.
Keep the item width, last-byte lookahead, pushback and NaN payload rules.

Native x86-64 LAND 127 trial `53232242432` saved 272 executable bytes in
`fscanf` and 48 in `sscanf` in each layout, with no change to data, BSS
or unwind size. The standalone `strtod` and `strtold` executables were
identical. The paired ordinary and special-value cohorts stayed within
the 5% or 1 ns gate. Native AArch64 run `53234578663` saved 476/480 bytes
in `fscanf` and added 40/48 bytes in `sscanf`, which remains smaller than
musl. The worst paired Arm median loss was 4.11% (alternate `%La`), below
5%. The first Arm harness accidentally required a glibc NaN-payload
match (`53229486773`); the measured group uses the pinned musl oracle.
Local AArch64 Verus verified 125 scan items and its object matched rustc.
On x86-64 the proof (`53234577819`), archive/object and native comparison
(`53234578385`), and live wrong-shift control (`53234578058`) passed.
The native Arm object/ABI and pinned scan gate passed (`53235751267`).
The real-link surveys also passed (`53235751363`, `53235751678`).
The mixed-case infinity and NaN payload cases are also in the
[scanner corpus](../../tests/scan-float/differential.c).

Scope: keyword matching as used by the narrow scanf reader. The proof
retains the checked length bound and caller item obligations; native
comparison with pinned musl tests the actual token and lookahead behavior.
The `lex` annotation is rekeyed to the edited body, with the same C2
stream-input premise and no new proof allowance. The inventory initially
refused the stale `spell` mutant anchor. Its extra-read/increment control
now targets the corresponding `len` boundary; the inventory self-test
passes, and the separate executing wrong-shift control remains live.
