# Try passing the narrow scanf decimal scale without formatting it

**2027-01-02 · Trial in progress**

The x86-64 scanner already knows the decimal scale before it writes a text
suffix that the narrow converter parses again. Pass it alongside the token
in a private bridge and use the existing exact narrow arithmetic. Keep
the old entry and its ABI, all public text conversion paths, hexadecimal
text, and the long-double and AArch64 scanner routes. Do not use the
binary80 ring for narrow rounding.

Check that the ordinary ratio-parser wrapper leaves the static scanner
links and that its replacement actually saves file-backed bytes. Compare
cursor state, rounding, flags, suppression, range and timing before
considering adoption. The existing token and result ownership obligations
are unchanged; no new assumed body is introduced. The paired driver
predeclares hexadecimal, long-decimal and far-range cases as rare. All
other cases must meet both prior limits; a rare loss is allowed only at
or below pinned musl's time in the same native layout.
