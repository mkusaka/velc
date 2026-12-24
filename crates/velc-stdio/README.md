# velc native stdio slice

Linux x86-64 SysV, velc-owned native programs only. Link the verified stdio object with
velc's own CRT and runtime/library. Do not add it to a hosted comparison
library: its standard stream objects intentionally belong to velc, not to
the hosting libc.

Public names: formatting and standard streams, plus `fopen`, `fdopen`,
`fclose`, `fread`, `fgets`, `fgetc`/`getc`/`getchar`,
`fputs`, `fputc`/`putc`/`putchar`, `feof`, `ferror`, `clearerr`,
`fflush`, and `fileno`. The three backing stream objects have hidden visibility.
Only live velc FILE handles (or NULL for fflush) are valid.
Supported fopen/fdopen modes start with r/w/a and accept '+'/'b'/'e'/'x';
fdopen append and close-on-exec flags are set on the passed fd, and a
successful fdopen takes ownership. Unknown mode syntax is rejected
rather than reproducing musl's behavior for every extension.

Streams start unbuffered. Explicit setbuf/setvbuf can opt into full or
line buffering, including read-ahead and update streams. Supplied storage
must remain live through close. Checked cursor arithmetic and paired
tests cover direct larger reads, read-to-write rewind and logical file
position. The bulk-read policy need not match musl's readv grouping.
Explicit fflush with unread data on a nonseekable input can report rewind
failure; closing a read-only stream ignores that failure.
The buffer plan checks append capacity, drained lengths, the caller storage
offset and partial-write tail accounting. A differential suite observes real
pipe visibility, newline, fflush(NULL), close and exit. Registration uses
atexit on the first buffered setup: exit ordering and implicit defaults are
not all equivalent to musl's. Basic input/output retries EINTR and tracks
persistent EOF/error flags, with clearerr resetting both. Unlocked aliases
share their implementations; there are no thread synchronization guarantees.
Additional paired tests cover position reporting with pending output,
flush-before-seek, rewind, EOF reset, reopen and non-seekable descriptors.
Changing access via `freopen(NULL, ...)` is unsupported. Pushback is
limited to eight bytes. `getline`/`getdelim` test embedded NULs, failure
before consuming a byte, EOF and ownership, not an exact allocation-growth
policy. String scanning is [separate](../velc-scan/README.md). Formatted
stream input, locking, general FILE layout equivalence and
general endpoint interposition remain outside this subset. fgetpos and
fsetpos use the LP64 first-word representation and retain the second word.

The supported format conversions are d/i/u/o/x/X, p, c, s, and literal %%,
with standard integer lengths hh/h/l/ll/j/z/t, field width or precision
from decimal digits or '*' and applicable flags -/+/' '/#/0. Target
pointer forms are based on tests against pinned musl 1.2.6. Binary64 f/F, e/E and g/G formatting uses
native GP, XMM and overflow slots and has a 4096 finite precision ceiling.
Hexadecimal floating point, long double, wide, positional, percent-n and
other unsupported forms are rejected with EINVAL. The four-mode comparison
covers 14,960 conversions plus interleaved register and stack arguments.
Earlier output may have been emitted when a later conversion is rejected.
Enable maximal compatibility builds only after the complete format and
stream semantics are tested, not solely from these subset results.

C callers must supply valid and correctly typed C variadic arguments,
proper va_list state for v-functions, a NUL-terminated format, valid source
strings under printf's precision rules, and for snprintf(n>0) a writable
region of n bytes that does not overlap the input. No raw C-region
validity is proved. Assembly initializes GP and XMM save areas.
Verified arithmetic covers FP argument positions, bounded decimal limb
steps, retained digit planning, notation and rounding decisions. It does
not prove the full decimal-generation algorithm, exact assembled string,
hardware floating environment or assembly.
The Verus module (`output_bounds.rs`) is linked from the exact production
release sources. The proved executable pieces include output/window and
terminator arithmetic; decimal-field lexical boundary, accumulation and
overflow; signed '*' width, integer magnitude, width/precision/zero pad
accounting; fixed-base quotient/remainder and whole digit rendering
(numeric reconstruction, case-appropriate digit alphabet, array bounds);
and bounded C-string length. The decimal and length loops share a single
explicitly trusted physical byte-load contract; the C pointer/ghost-view
relation is trusted under the relevant function precondition.
The same module proves FILE mode scan and flag composition, the
`size*count` representability check shared by fread and fwrite, and
the fgets writable-window bounds plus terminator index. The FILE
lifetime and allocation invariants, kernel read/write/close/fcntl,
raw store, full grammar and varargs are outside the machine-checked
scope. The fgets character/EOF and byte-store adapters are explicit
trust boundaries.
Verus-emitted and ordinary Rust objects are required to match byte-for-byte.

```bash
# From the repository root after bootstrap and refs:
make static-tests
```

The check builds Rust/assembly only, verifies the bound module, runs
Clippy, links one identical C object twice (velc and exact musl), verifies
no unresolved final ELF names/dynamic dependencies for velc, and compares
stdout and stderr byte-for-byte. There are 26,166 snprintf/vsnprintf
formatting checks (267 cases × 49 capacities × two entry paths), including
stack varargs, canaries, and inputs immediately adjacent to an inaccessible
page. Separate negative cases check unsupported forms/percent-n side
effects, width and output range, and fwrite multiplication overflow.

The second compiled smoke program covers fopen/fdopen modes,
O_EXCL and FD_CLOEXEC, actual append behavior and fd ownership, reads
across EOF with partial items, eof/error state and clearerr, character
and line I/O with a NUL terminator immediately before an inaccessible
page, and input error propagation through EBADF.

The extended format grammar checks literal, flag, length and conversion
decisions, GP save-area cursor advancement and bit-exact narrowing.
A second C test compares 165,648 formatted bytes across stack destinations,
allocated results and pipes. The ownership plan for an allocated result
requires the second pass to match the planned size. There is also a
caller-ABI negative for a malformed GP cursor, and a linked fault suite for
allocation failure, EINTR, short progress, permanent errors and zero writes.
Transfer progress and EOF/error update decisions are checked; individual
FILE storage, synchronization and exact byte effects are still boundaries.
