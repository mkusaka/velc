# Unsigned-byte getdelim compatibility profile

POSIX.1-2017, Open Group Base Specifications Issue 7, getdelim()'s
[DESCRIPTION](https://pubs.opengroup.org/onlinepubs/9699919799/functions/getline.html)
requires a delimiter representable as an unsigned char of equal value
and reading until a matching character. The returned line includes the
delimiter; its trailing NUL is separate. See the
[POSIX description via the 3p manual](https://man7.org/linux/man-pages/man3/getdelim.3p.html)
if the Open Group page fails to load. This fixture uses only int values
0–255 and never tests out-of-domain arguments. It preserves Velc's
existing first-equal-byte behavior independent of refill or output
allocation. It does not emulate the narrower, position-dependent
reference behavior below.

The comparison compiles a single C object with the Velc SDK and runs it
against pinned musl 1.2.6 (9fa28ece75d8a2191de7c5bb53bed224c5947417),
Velc's native static archive, and the Velc-owned dynamic loader/library.
Each run creates only an owned, anonymous tmpfile() and supplies a
four-byte record [d, d^0x55, d, d^0xaa]. The warmed case prepends a byte
and consumes it using fgetc before getdelim. Returned bytes (even NUL),
count, file position before/after the next fgetc, next read, EOF, error
and errno are asserted, not just counted.

| Stream/output state | musl for d = 0x80..0xff | velc for d = 0..0xff |
|---|---|---|
| Fresh buffered FILE, initial NULL line | First byte skipped; ends at second d; count/position 3, next byte d^0xaa | Count/position 1, next byte d^0x55 |
| Buffered FILE warmed with one fgetc, initial NULL line | First d matched; count 1/position 2, next d^0x55 | Same |
| Unbuffered FILE, initial NULL line | First byte skipped; ends at second d; count/position 3, next d^0xaa | Count/position 1, next byte d^0x55 |
| Unbuffered FILE, allocated 16-byte line | Both d bytes skipped as delimiters; returns all 4, EOF, next read -1 at position 4 | Count/position 1, next byte d^0x55 |

For d = 0x00..0x7f all four cases match; the warmed case matches for
all 256 values. Total: 640 exact pinned rows, 384 scoped differences,
and 1024/1024 native static versus owned dynamic. The pinned source
[src/stdio/getdelim.c](https://github.com/ifduyue/musl/blob/9fa28ece75d8a2191de7c5bb53bed224c5947417/src/stdio/getdelim.c)
uses memchr for the cached slice, but compares a freshly read byte
after storing through signed char in its scalar branch. In the
unbuffered NULL-line fixture, growing the output buffer pushes the
second delimiter back into a one-byte buffered position; the preallocated
variant makes that growth (and hence the buffered match) unnecessary.
This evidence is for the pinned x86-64 signed-char build, not all musl
versions or configurations.

## Optional musl-1.2.6 build mode

The standard profile above remains the default. The dedicated compiler
configuration `velc_getdelim_musl126` selects a reference-style state
machine only when the original int delimiter is 128 through 255.
ASCII delimiters, getline, and all other arguments retain the standard
implementation. No environment or per-stream runtime switch chooses this
profile. The compatibility path uses the actual locked unread window
rather than guessing about a new stream, reproduces the 1.2.6 growth
and retry rules, and makes the freshly read byte eligible through signed
char equality only when there is space to admit it. If the byte must
be put back across growth, it becomes part of the next cache search.
On allocation denial it commits the fitting cached prefix, preserves
unreplaced storage, and sets the FILE error. Impossible capacity arithmetic
is guarded by EOVERFLOW rather than generating unchecked pointer offsets.

Run `bash tests/fgetln/legacy-check.sh OPTIONAL_ARTIFACTS MUSL_PREFIX`
against the opt-in build, not the default output. It requires all 1,024
initial rows to match pinned musl in native static and owned PIE. A
separately generated corpus (90 buffer×file/pipe×capacity combinations,
pre-read offsets, variable high-byte/repeated-delimiter input and an
empty nonblocking pipe followed by a retry) additionally requires 16,366
exact rows, alternating getdelim and its same-address weak __getdelim
alias. It compares capacity, byte digest, position on seekable streams,
return, errno, error and EOF. Two real wrapper-controlled low-memory paths
validate equal-size duplicate realloc retry/failed cached commit and
larger-retry failure followed by exact-size success. Only the latter fault
probes are static; no claim of injected interposition into the owned DSO.

Verus checks cache search and actual growth arithmetic, fresh admission
and signed comparison, and the fitting cached prefix after allocation
failure. Native FILE ownership/locks, callbacks, physical I/O and C
allocation/pointer effects remain trust boundaries. Verus does not
establish whole-library musl equivalence. Numerical output here is
correctness evidence, not a performance comparison between profiles.

### Build selection and distribution

`make build` and the existing default SDK preserve POSIX unsigned-byte matching.
On this defined input domain, that is not a claim of bit-for-bit musl compatibility.
Use `make getdelim-musl126` to build the explicit pinned-musl behavior under
`target/getdelim-musl126`. For example:

    VELC_OUT="$PWD/target/getdelim-musl126" tools/velc-cc program.c -o program
    python3 tools/package_sdk.py create --stage target/getdelim-musl126 --output velc-getdelim-musl126-sdk.tar.gz

This is a separately named allocator/ISA-default build, not a CPU feature or a
globally enabled switch. It uses the same ABI, other archive members and CRTs;
only the verified stdio member differs. The SDK records its chosen policy.
`make check` builds both and tests both from the actual static archive and owned
interpreter. The named policy is scoped to delimiter values 128 through 255
on the pinned x86-64 platform, not a claim about all other behavior of libc.
