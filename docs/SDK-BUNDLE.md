# Local x86-64 Linux SDK

This is an experimental, partial Linux x86-64 native libc. It is not a replacement for the host libc. The project license is undecided; this local evaluation package is not a distribution license.

Unpack in a private directory. From inside `velc-sdk`, run `sha256sum --check SHA256SUMS`. Then:

```sh
printf '%s\n' '#include <stdio.h>' 'int main(void) {return puts("hello from velc")<0;}' > hello.c
bin/velc-cc hello.c -o hello && ./hello
bin/velc-cc -static-pie hello.c -o hello-pie && ./hello-pie
bin/velc-cc --velc-dynamic hello.c -o hello-dyn && ./hello-dyn
```

The driver needs Bash, GNU binutils and an x86-64 C compiler. No reference musl or Rust compiler is needed to build or run the example. Keep the whole SDK together. Static executables do not depend on its later location; a dynamic executable records the SDK interpreter's absolute location. Re-link dynamic programs after moving the SDK. Do not install its interpreter under the system loader path or add it to a host search path.

The relative file manifest detects accidental damage, not malicious replacement or provenance from a trusted signer. Build inputs, exact five runtime file hashes, and the per-symbol proof ledger are in `evidence/`. A checked local property is not a complete proof of the C API. For source reproduction and the supported ABI, use the matching source archive. See `notices/` for third-party credits.


The default SDK uses the POSIX unsigned-byte getdelim rule. To explicitly
reproduce musl 1.2.6's high-byte delimiter behavior on x86-64, build with
`make getdelim-musl126` and package `--stage target/getdelim-musl126`. Its
`evidence/sdk-build-inputs.json` records this selection. Recompile/relink
applications against that SDK; do not mix the archive and interpreter from
different profiles. This targets getdelim, not global musl ABI conformance.

At packaging time the declared delimiter policy is checked against the successful
stdio verifier's actual function inventory. The packaged archive's stdio member
must match both the ordinary and verified member digests in the build manifest.
This detects mismatched or relabeled build products; it is not a signature
against a party able to replace all inputs and receipts.


The normal pinned musl 1.2.6 x86-64 crt1.o and Scrt1.o are separately
checked against the native archive and interpreter. The tests supply the real
application main, constructor/destructor arrays, argc/argv/environment, TLS
and exit callbacks. This does not establish support for musl's separate
self-relocating rcrt1.o or imply a general ABI promise for arbitrary programs.
The SDK still installs neither musl startup objects nor a system runtime.


For the combined high-byte delimiter and nine-alias policy use
`make stdio-musl126` then `--stage target/stdio-musl126`. The original
`target/getdelim-musl126` remains the narrower policy, with independently
callable unlocked extension bodies. The combined policy routes the nine
weak extension names to the ordinary functions exactly as pinned musl does.
The SDK receipt records the actual typed address relationship in both
libc.so and the verifier-matched stdio.o in the archive. Relabeling either
profile as the other is rejected, even though both contain the same
high-byte delimiter policy. This is still the same baseline x86-64 ISA.

With ordinary ELF startup the runtime now supplies the pinned weak `_init`
and `_fini` fallback symbols. They are not public-header declarations and
do not substitute for a program's constructors or destructors. The original
x86-64 musl crt1/Scrt1, crti/crtn and actual executable .init/.fini fragments
are tested separately against both owners; no pinned CRT object is shipped
in a velc runtime. Original musl rcrt1 self-relocation is still unsupported.
