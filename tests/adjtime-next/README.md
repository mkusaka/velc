# Read-only stage design; not a qualified product test

Neither libc call in query.c has a non-null input. Only test after the
existing qualified timex route and this source's live modes=0 contract
have passed separate review. Require rc 0/no stderr, pinned and candidate
static same C object, then same PIE if available. Do not log or compare
time-varying offset values. Clock permissions or missing support are
failures of the intended test environment, never successes.

No native non-NULL test is included, even for anticipated EINVAL. For
later local verification, exercise the pure executable planner/split
helpers directly using synthetic values (never invoke the C entry
with non-NULL input). Include separate asymmetric maxima, intermediate
multiply overflow even if later addition fits, signed-add overflow,
negative offsets around exact multiples of 1000000, and i64 endpoints.
Mutants: replace the original sec maximum with 999; change signed
quotient remainder correction by one; require actual verifier rejection
for each named contract and no output object. Checking a source-level
mutant is not a kernel effect test.

Ordinary C ABI requires GNU/BSD scope, exact timeval pointer signatures
and native LP64 layout; verify other feature modes leave adjtime
undeclared. Syscalls/pointer I/O remain outside proof and clock
adjustment behavior is not tested. Pin C signed-overflow source inputs
are undefined; velc refuses them with EINVAL before routing. No new
symbol availability, full compatibility or proof claimed until staged.
