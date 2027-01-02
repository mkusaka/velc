# Check native clock and priority results

**2027-01-02 · Result checks**

Keep musl 1.2.6's C boundaries where the compared entries call the same
callee. The time setters pass a realtime clock selector and normalized
native timespec to `clock_settime`, already checked at its syscall boundary.
Check the no-call errors and frame. `nice` compares the query threshold,
clamped request, ordering, exact self selector and errno translation.

The CPU-clock ID check observes the native `clock_getres` request and the
output frame, using all zero-or-error Linux statuses. The `clock` check is
limited to the direct process-clock service, not musl vDSO dispatch. The
pthread entry encodes a symbolic native TID snapshot, not a lifetime or
memory-order claim; its relaxed load is recorded in `verification/atomics.tsv`.

The delay checks compare the native request, alias between request and
remainder, cancellation route and normalized interruption remainder. Timer
replacement checks the four input words and uses any normalized old timer
on success. Musl's `ualarm` reads an uninitialized old timer on failure, so
its comparison is limited to success. The first use of `ctermid` checks
its static path without setup, and the caller-buffer path checks the frame.

Every control names the assertion and file. No product unsafe code or new
trust; test module declarations are erased from shipped builds. Native
status, caller storage rights and the named external boundaries remain
premises. No actual clock changes, scheduler actions or signals are tested.

The first x86-64 trial (53224503438) lowered the timer-array equality to a
`memcmp` loop and hit its unwind assertion; that did not count as a refusal.
Compare the four timer words directly rather than increasing an unwind limit.
The next x86-64 trial (53225832340) could not execute a C string literal in
Kani. Use the same NUL-terminated bytes via a byte literal in `getlogin`,
and compare the native objects. Reanchor the existing getenv trust row
without changing its premise or adding a trusted site. That trial also exposed a mismatched
synthetic `uname` oracle: non-status words could truncate to zero as a
C int. Generate the Linux ABI's zero-or-negative-errno replies directly.

The resource-limit check models zero or Linux error on both the native and
legacy requests. It compares the live input or scratch output and errno;
legacy `setrlimit` remains single-thread only. The live baseline already
proves `pathconf` and `fpathconf` in Verus; their redundant draft harness is
not part of this batch. The name checks compare LOGNAME and `ttyname_r`
delegation, and the first use and reuse of the static ttyname buffer.
The UTS wrapper trial still failed its caller-frame assertion with typed
status (53227345236). The frame check and control remain in diagnostic
source 840b8721; neither hostname nor domainname receives result credit.

The six timestamp adapters compare their operands at the interposable
`utimensat` call, including both timestamp words, flags, nulls and the
invalid-timeval no-call branch. The checks compare defined C conversions;
the wrapping extension for signed overflow adds no assumption about musl.
They do not promote the underlying `utimensat` fallback verdict.
