# Independent memory-primitive differential test
Linux x86-64; native C compiler and the exact musl installation compiler wrapper.

```bash
./run.sh /absolute/musl-prefix/lib/libc.so /absolute/libvelc.so ./results
./negatives.sh /absolute/musl-prefix/lib/libc.so ./controls
```

The first command runs a deterministic guarded-page matrix for C memcpy, memmove, memset
and memcmp against actual glibc, pinned musl and the candidate shared ELF. Both libc host
environments execute the candidate. Caller-side builtins are disabled; the address for each
candidate/reference symbol is confirmed by `dladdr` and the intended file's device/inode.
The candidate is rejected if it declares a runtime library or unresolved dynamic symbol.
Calls verify the return pointer or sign, copied/filled bytes, and full-page canaries;
`memmove` uses a pre-operation snapshot, and covers actual overlap in both directions.
Range sizes include zero, scalar and common vector boundaries, and whole-page accesses
with adjacent guard pages. Two guarded mappings provide independent source/destination
alignment. Legal zero-length coverage uses valid addresses or the page endpoint.
Raw unequal `memcmp` returns are compared byte-for-byte to musl; glibc need only match
the standard sign. Input hashes and individual logs/results are preserved.

The paired controls prove the harness accepts a correct fixture, rejects a one-byte
overread touching a guard page, rejects a missing symbol even if the handle could resolve
it from its dependency, and rejects a valid-sign-only memcmp when musl exact behavior
is requested. Fixtures are not candidate implementations.

This is sampled observable behavior for four symbols of one shared ELF; it is not the
complete libc ABI, a machine proof, a guarantee for untested sizes/platforms, or validation
of the independent static archive. The candidate was tested with initialized inputs in this
harness. Tests do not depend on a Rust libc.
