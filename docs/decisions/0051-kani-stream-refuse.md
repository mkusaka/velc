# 0051: Check the return from Stream::refuse

**2026-12-31 · Adopted**

Run the shipped `Stream::refuse` and `streams::refuse` Rust bodies with
Kani's default memory checks and `uninit-checks`. Construct one fresh
stream via `File::borrowed`, with any i32 file descriptor and error number.
No loop needs an explicit unwind bound. Supply a writable i32 slot via
`crate::streams::__errno_location`; this models only the address, not
real thread-local storage or libc. The generated assertion checks the
entire Verus ensures, `r == -1`. It does not assert the stream status,
orientation or the written errno value. Returning 0 instead must fail
that assertion without a memory-check failure.

Trial 52855176627 failed to resolve the stub when it named an unqualified
errno-location function. Trial 52856678332 passed the qualified stub and
its wrong-return control on AArch64 and x86-64. Keep the stub local to
this check; do not replace the Rust body or turn off initialization checks.
Replay with `verification/bounded/trusted/check.py --suite stdio` and the
pinned Kani and vstd arguments from `.github/workflows/trusted.yml`.
