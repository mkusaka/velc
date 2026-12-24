# Private legacy MD5-crypt compatibility slice

This owner is dormant until deliberately installed as a separate static member.
It must not appear in the installed headers or dynamic symbol table. Keep its
archive GLOBAL DEFAULT FUNC definition; interpreter-only hidden linkage
belongs at full integration, not by hiding the static definition.

Run bash tests/s92r-cryptmd5/replay.sh /path/to/exact/musl-prefix with
the project's pinned toolchain in VELC_TOOLS and
RUSTUP_TOOLCHAIN=1.100.1-x86_64-unknown-linux-gnu. Both static links use
the identical C object. The reference pulls the actual pinned crypt_md5.lo;
the candidate explicitly inserts the ordinary/Verus-identical owner
without that reference member. Ancillary C runtime in both is pinned musl,
not a claim of an integrated Velc build. Only bcmp, memcpy, memset are imported.

Scope: input cap/short strings, historical settings, raw synthetic bytes,
known self-test output, NUL/guards/canaries, errno and return identity.
No real credentials, new default, dispatcher, security-strength proof,
or proof of compression/round arithmetic or raw C pointer validity.
The executable Verus contracts cover padding slot/spill and output positions
only; exact pinned interoperability is bounded to the synthetic tests.
