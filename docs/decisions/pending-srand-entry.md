# Check the seed passed by the srand entry

**2027-01-01 · Trial**

The C entry now checks that the relaxed store receives the zero-extended
32-bit value `seed - 1` modulo 2^32, including seed zero. The existing atomic
store stays in the checked implementation. Its erased receipt names the
operand of that store, not the content of the global cell after another
thread could have written it. No new executable trust or C precondition.

The wrong inner body changes the store operand and must fail its contract;
the wrong C entry forwards a different seed and must fail its assertion.
`tests/rng/smoke.c` calls `srand` at the start of each sampled sequence;
`tests/aarch64/math/probe.c` also reseeds mid-sequence. The comparison
baseline is `61089ff16b9764250eea4076cffe87aa2a27e7c2b64165086bd10d150e3e469a`.
