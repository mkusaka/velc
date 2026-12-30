# Before the first change

- Read the [implementation policy](docs/implementation-policy.md) before moving
  code. Preserve musl 1.2.6 behavior, C ABI and interposition on both targets.
- Follow the [proof guide](docs/proof-guide.md) and [assurance inventory](verification/README.md).
  Prove executing code, state target and scope, name the [trust assumptions](docs/assumptions.md),
  and show a wrong version fails for the intended reason. Overlap between
  tools is welcome. Do not weaken a check to get a pass.
- Follow the [crate structure](docs/structure.md). Compare Verus and rustc
  objects and check the affected ABI, behavior, speed and size on both targets
  as applicable. Proof-only and verification-tool changes leave runtime
  objects, ELFs and ABI unchanged. Keep evidence and trust pins under review.
- A trial or a choice between tools ends with a [decision record](docs/decisions/README.md)
  in the same change, including failures and refusals.
- Follow the [test policy](docs/test-policy.md): focused checks first, then
  independent review and full CI on the exact landing commit. Keep public
  files and commit messages in English and free of private details.
