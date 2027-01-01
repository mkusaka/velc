# 0149: Replay only failed native reference observations

**2027-01-01 · Adopted**

The dynamic fork stress test in 53147718310 reported 58 of 60 successes
with musl and 60 with Velc. The original fixture did not report individual
child failures, ignored unsuccessful `fork` and `waitpid` calls, and used a
non-atomic thread stop flag. The Python timeout would have reported
`timeout`, not a partial count. The revised fixture checks the system calls
and prints child exit statuses and signals, including a child alarm.
A diagnostic run of 120 unmodified-schedule musl trials on x86-64 passed
all 60 children every time (53150098814). The original cause is not
established by that run. Musl's `queue_ctors` can reject a `dlopen` in a fork
child if a vanished thread was constructing the DSO. `dlopen` in the child
of a multithreaded `fork` is not an async-signal-safe operation.

Also, in 53150338908 GNU make's `features/output-sync` reported 17 of 18
checks under static musl and 18 of 18 under Velc. Following the upstream
libc-test driver's rule, run Velc once and preserve its first result. For
fork, require all 60 children even if musl also fails. Retry only a partial
musl count, and require one complete matching count. For apps, run a fresh
musl suite once only when every different row is a musl failure whose Velc
counterpart passed; require the replay to match Velc. Missing, skipped and
untested rows and differing first-pass successes do not qualify, and there is
no replay after a Velc run with a recorded exit status of a signal, even if
musl's shows one too. BusyBox's and make's own runners report a test that
ended by a signal as a plain failure, so this rule does not see it there. The
replay excuses only rows that Velc passed: a row that fails alike under both
libraries counts as equal with or without a replay, as it did before. Keep and print the
initial discrepancy. Known equal failure rows in app suites still compare
as before. No runtime or review-pin changes are part of this test fix.
