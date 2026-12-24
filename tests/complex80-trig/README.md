Compatibility, not full binary80 math. Pinned musl implements ccoshl
and csinhl by x87 narrowing of both components to binary64, then
calling ccosh/csinh and widening to SysV ST0/ST1. ccosl rotates in x87
before narrowing; csinl also rotates back after widening. The actual
owned instruction path reflects directed rounding and signed zeros.
This assembly/ABI and hardware FP state are tested only. Four native
static/same-PIE configurations agree on 960,000 raw two-component
value/state rows. The finite witness csinhl(1000+i0) demonstrates
overflow specific to binary64 although true extended sinh is finite.
