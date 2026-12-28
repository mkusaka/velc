# Native static wide integer conversions

Linux x86-64 LP64 with signed 32-bit wchar_t. Implements wcstol, wcstoll,
wcstoimax, wcstoul, wcstoull and wcstoumax. The musl v1.2.6 archive defines
all six as strong default-visible FUNC, not weak aliases. This patch does
not add any other public or private aliases. Static SDK includes
wchar.h and inttypes.h prototypes, checked with both C11 and C++17.

The same source file still implements narrow strto*'s radix, digit,
overflow and cursor logic; only the FFI read's code unit now has a
trivial per-crate projection. The narrow release archive member before
this patch and the newly compiled narrow object compare byte-for-byte
equal. Wide has an initial maximal iswspace-compatible scan and
non-ASCII-to-invalid conversion before entering the shared logic. Pinned
musl treats C and C.UTF-8 alike here, including particular non-ASCII
spaces and exclusions. On the Linux signed wchar ABI negative code
units project through the low byte to preserve observed behavior;
this is not a general Unicode input interpretation or a promise about
other platforms.

Guarded native paired results: 1,714,788 exact records for value,
errno, endptr/no-endptr, all bases 0 and 2–36, invalid bases, mixed/high
and negative wchar_t values, raw NUL guard edge, 64-bit limits and long
overflow, and both locales. The original pinned libc-test wcstol
functional executable passes. Verus checked 28 wide and 27 narrow
units, both actual objects byte-identical with the normal compiler.
The shared proofs cover accepted prefix/digit structure, maximal span,
accumulator overflow and saturation. Wide proofs add the first
non-space index, signed byte projection, and correct element end offset.
That the first character that counts as zero ends the text for the shared
parser is proved (`characters`). Trusted are the promises of the C caller
about the string and the end slot, stated in `velc_base::caller`, and TLS errno
publication.

Stage: `python3 stage.py REPO NEW_OUT`, then review, run git apply --check,
apply, and rerun `make wcstol-parity`. No review hashes are auto-approved.
The native gate tests actual archive member identity, no unresolved
symbols or dynamic loader, and includes three mutation checks. It
does not claim the shared narrow parser or all non-C locales are broadly
equivalent beyond their own measured/specification scopes.
