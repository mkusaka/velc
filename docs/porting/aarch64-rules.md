# AArch64 porting rules

These rules apply to every change that adds Linux AArch64 support.

1. The compatibility oracle is musl 1.2.6 at
   `9fa28ece75d8a2191de7c5bb53bed224c5947417`, built natively for AArch64.
2. x86_64 stays a supported target with its own tests and proofs. Code that
   depends on the machine is under `#[cfg(target_arch = "x86_64")]` with a
   sibling under `#[cfg(target_arch = "aarch64")]`. A difference from musl in
   shared code is fixed for both targets, and both are tested again.
3. Never change, weaken or remove an existing proof, contract, test or
   compile flag. No new `assume`, `admit` or `external_body` without a stated
   machine or FFI boundary.
4. No existing Rust libc or musl binding, no embedded musl or glibc source or
   object, no fallback to a host libc and no input-specific special case.
   Algorithms with an upstream origin keep the upstream notice.
5. `long double` is IEEE binary128. Plain `char` and `wchar_t` are unsigned.
   Floating status lives in FPSR and control in FPCR.
6. Report a comparison as a match only when the two programs were built from
   the same source and run natively under the same conditions. Record every
   difference, including known ones.
7. Code, comments, tests and messages are in English.
