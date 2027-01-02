# Pending: Carry UTC conversion and errno effects through the C entries

**2027-01-02 · Trial**

Use the existing Gregorian conversion and representable-year bounds for `gmtime_r` and `timegm`. The result covers the actual output record, including UTC offset, zone pointer, weekday and year day. I35 lends a `time_t` and a writable `tm` only on success for `gmtime_r`. For `timegm`, the initialized inputs are just the first six named fields; the ABI offsets are checked and no reference to a fully initialized `tm` is needed. Only on success do those six rights join the output tail and become one structured store. On failure, keep the input and output rights as they were.

The two failure paths pass `EOVERFLOW` to the actual A9 framed errno store. In success a timestamp of `-1` is a valid value, not a reason to write errno. O12 records the pinned immutable UTC literal projection. Neither the old `gmtime` static result wrapper nor local calendar conversion is promoted. Require exact object comparison; reject a changed field load, output pointer, encoded return or errno operand. Native probes distinguish the overflow frame and a real negative-one timestamp.

The first verification exposed the crate visibility of the ghost preconditions and the missing invariant mask of the standard range method. Keep the C symbols unchanged and localize the proof-side contracts. Spell the two range tests as comparisons, and require the native object comparison to confirm the lowering. The wrong-result control changes the actual successful return by one and checks its equality to the encoded seconds. The UTC literal property test calls the production leaf in the parent module, not the generated test function of the same name.
