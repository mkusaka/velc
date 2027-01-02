# Try the binary80 ring cut for narrow decimal scanf

**2027-01-02 · Trial in progress**

Send the x86-64 scanner's binary32/64 decimal fallback through the
same decimal ring as binary80. Round the retained integer and tail
ordering to the target quantum rather than casting a rounded long
double. Keep normal admission, suppressed-assignment policy, flags,
hexadecimal handling and the public `strto*` engines unchanged.

The LAND 129 attribution measures 5,106 B for the narrow engine and
1,508 B for its byte-oriented ratio wrapper. Determine whether the
ratio engine actually leaves the scanner links after specialization.
A rational model compared cut classification with ratio classification
at 273,376 sign/mode/sticky combinations; dropping the tail ordering
failed at a halfway edge. The model does not establish that the real
ring always supplies the exact normalized cut. Test that boundary,
including the first two subnormal midpoints and suppressed conversions,
before considering adoption. No new trusted body is introduced.

The initial x86-64 verify run 53257376828 and pinned scanner differential
53257384582 passed. The paired variant defers slicing the retained digits
until fallback and uses the existing checked guard-width policy.
