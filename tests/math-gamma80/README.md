# Binary80 gamma
The actual configured musl v1.2.6 x86-64 binary80 source, based on the
OpenBSD Moshier recurrence, polynomial ratios and Stirling/reflection paths,
is represented in a reviewed Rust/no_std x87 assembly owner. It does not
narrow the argument or forward the computation to host libm. Calls resolve
to owned expl, powl, sinl, floorl, fabsl and __fpclassifyl. Source hashes
and license are retained in crates/velc-gamma80. Regenerate using
`python3 crates/velc-gamma80/regenerate.py MUSL_SRC CONFIGURED_BUILD`.
The local Horner evaluator shares no symbols with another owner.

The five real coefficient-table calls take their degree from gamma80_degree.
Verus checks that the eight-entry P needs degree 7 and the four nine-entry
tables need degree 8. Regeneration asserts each assembled table size;
table-to-call mapping and physical Horner traversal remain reviewed assembly.
The verification negative changes installed P degree to 8; no object emitted.
x87 arithmetic, table values, ABI, accuracy, and exceptions are not proved.

Strict parity is four ways from a single C object and one unchanged PIE,
480,000 rows per route, x87 PC 24/53/64, all RC values, varied SSE state,
seeded sticky flags, raw result, CW/SW, MXCSR and errno. Traps are masked.
The unmodified stock tgammal driver exits zero and prints nothing on all
four routes. Independent mpmath 1.3.0 at 180 decimals is diagnostic only for
2,549 sampled canonical, finite PC64 inputs (excluding poles, extremely
tiny inputs and |x|>1755): binary80 raw-encoding distance maxima by x87 RC
are 1, 2, 3, 4. No global accuracy/correct-rounding claim.
