# Share the floating significand loop across widths

**State:** not retained; frequent inputs missed the timing gate.

The ordinary x86-64 bounded lexer built different copies for 72-word
narrow conversion and 24-word extended conversion. Both count the same
significant and discarded digits. The extended decimal workspace only
needs the retained input span; the other routes also build a coefficient.
A single loop per input representation now takes capacity, digit limit,
radix and coefficient admission at runtime. The compact plan and the
scanner's byte window are unchanged.

The checked append now takes a slice with the same exact carry,
untouched suffix and capacity postconditions. It also preserves the
slice length. The first-word hex append, digit origin, fractional count,
kept/discarded count and sticky helpers keep their contracts and controls.
No new trust site or assumption is needed.

Initial native runs 53123707882/53123718706 stopped at a capacity
binding unused after proof erasure. Making it ghost fixed verification
(53123966679 and 53124225097). The native pair 53123979565 saved 569
bytes per scanner link and 1,007 bytes in `strtod.o`, but grew standalone
`strtod`/`strtold` by 1,562/811 bytes. Short `strtod` took 1.138 times
main, the 19-digit case 1.119 times, and `sscanf %lf` 1.069 times.
That exceeds the 5 percent gate; hexadecimal and wide decimal also
remain slower than musl. Do not retain this outline.

Revisit the full lexical projection with a smaller returned record,
or admit the frequent single-word decimal input ahead of the shared
path. Do not add a second general digit loop.
