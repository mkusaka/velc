# Share the floating significand loop across widths

**State:** trial pending native evidence.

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

Retain only if native links shrink and the width sharing passes the
existing portable and held-out cases and the paired timing gates. If
call overhead costs the frequent paths, the remaining alternative is
sharing the full lexical projection with a smaller returned record,
not adding a second ordinary digit loop.
