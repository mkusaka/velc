# 0188: Hold the uniform-width UTF-8 speedups

**2027-01-01 · Trial not adopted**

After the static startup hand-in, compare the remaining two- and
four-byte cases with the full native conversion matrix. The three paired
runs kept lengths, C and UTF-8 locales, count/write, reverse conversion,
malformed input and the A/A control. A homogeneous speedup alone is not
sufficient to replace the current shared decoder.

- 53182261509: pairing adjacent two-byte characters brought Arm
  `mbstowcs` at 384 words down from 1,177 to 850 ns, versus musl's
  1,044 ns, but regressed the mixed Arm path. Reject the packed four-byte
  trial as well: a later byte must not be read after a non-continuation
  that musl already rejects, even if the test strings are all terminated.
- 53182761456: an Arm-only uniform prefix using the existing scalar
  checks brought the two- and four-byte writes down to 646 and 1,309 ns,
  respectively, but raised the 384-word ASCII/2/3 write from 1,215 to
  1,302 ns and added 716 B isolated text.
- 53183204585: dispatching the prefix outside the shared decoder improved
  those pure writes on both CPUs (Arm 656/1,310 ns versus musl
  1,045/1,557; x86-64 254/619 ns versus musl 498/696). It still regressed
  short heterogeneous and Arm three-byte cases and added 728 B Arm and
  1,184 B x86-64 isolated text. Reverse encoder text was unchanged.

Keep the step 121 decoder. A later prefix trial must avoid re-decoding a
character when the width changes, and show that the extra dispatch does
not slow the existing mixed and short cases. No runtime change in this
follow-up.
