# UTC decomposition theorem (Linux LP64)

For every signed 64-bit epoch second, the executable decomposition returns
a value exactly when the UTC calendar year can be represented as an i32
tm_year. The proved half-open epoch interval is
[-67768040609740800, 67768036191676800). Its endpoints are computed in the
proof from Gregorian January dates. Floor division, not truncation toward
zero, governs negative days and weekday. The decoded date lies in that
civil year's leap-sensitive half-open January interval, and yday and weekday
agree with the UTC epoch day. This strengthens the existing Gregorian
decode/encode theorem; it is not a separate arbitrary date-triple uniqueness
or raw C record/pointer/errno proof.

A deliberate executable mutation incorrectly refusing time_t -1 was
accepted by the original contract and is rejected by the stronger contract.
No compiled bytes are changed.
