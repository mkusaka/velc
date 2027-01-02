# 0259: Give fixed UTF-8 and UTF-16 conversions a Unicode loop

**2027-01-02 · Adopted**

The step 126 survey's 256-byte UTF-8 to UTF-16LE row was 2.1–2.4 times
musl. Musl decodes one scalar and writes the destination representation
directly. Velc entered the generic stateful/codepage loop and staged up
to two encoded characters even though these descriptors cannot produce
a shift, substitution or pair of scalars.

Use the existing UTF-8 codec and shared checked UTF-16 endian and
surrogate helpers for UTF-8 to UTF-16LE/BE and default UTF-16, and
explicit UTF-16LE/BE to UTF-8. The loop keeps C cursor values locally
and publishes only completed characters, including before returning an
error. ASCII runs write complete units directly. This keeps EILSEQ and
EINVAL ahead of E2BIG for an invalid next character and preserves the
same bounded overlap rule. Stateful BOM input, codepages and other
encodings retain their existing routes. The proof checks scalar and
byte counts and endian encoding; raw buffer effects retain the C caller
and bounded-copy assumptions. There is no added external proof body.

Trials: 53228923573 removed generic staging but still trailed on some
mixed and four-byte rows. 53230225408 kept the cursors local; it improved
those rows but left the ASCII loss, and Rust formatting and an invalid
Verus visibility modifier stopped qualification. 53232267327 added the
ASCII run, keeping the mixed results and closing the ASCII loss. In that
run the survey row was 1,031/1,124 vs musl 1,195/1,225 ns on Arm and
482/468 vs 510/517 ns on x86-64. The Arm audit correctly detected the new
internal call names; update the two affected runtime entry rows. Static
and owned PIE checks use every scalar in four directions and guarded
malformed, short, overlapping, and output-limited cases. The first
exact qualification (53234600926) passed the scoped proof, assembly,
native fixtures and wrong versions on both CPUs. Its x86 full matrix
stopped at a pre-existing C string literal lint in `velc-makeshim`; use
the updated step 127 base carrying the independent fix. A subsequent
run (53237081242) encountered stale annotations for the removed FFI key
mask wrapper. The step 127 pin includes that separate ledger fix.
53238572355 found the inherited key-mask assembly pin and failed sort
and leaf gates. After their independent fixes, 53242463264 passed Arm
qualification but stopped at x86's inherited `getlogin` name row. The
subsequent landing tip supplies the corresponding runtime entry row.
