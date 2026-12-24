# velc-stdio

Streams and formatted output for Linux x86-64 and AArch64. Link the object
with velc's own CRT and runtime: the standard streams belong to velc, not to
a hosting libc. `FILE` is opaque and its layout is not musl's.

## Streams

`streams.rs` keeps the stream state of musl 1.2.6: a read window
(`rpos`/`rend`), a write window (`wbase`/`wpos`/`wend`), a buffer with eight
bytes for pushback in front of it, a newline that triggers line flushing and
the orientation. Streams are fully buffered with 1024 bytes, a terminal is
found by the first write, and stderr is unbuffered. A backend supplies
read, write, seek and close; files, cookies, memory streams, wide memory
streams and pipes share everything above it. The order and size of system
calls and callbacks match musl, including one `readv` or `writev` for the
buffer and the caller's data.

Deliberate differences from musl:

- `fread` and `fwrite` refuse a `size * count` that overflows (`EOVERFLOW`).
- A cookie callback that claims more bytes than it was given is an error.
- `setvbuf` on a stream in use does not let later calls leave the buffer.
- `__freadptrinc` stops at the end of the read window.
- Offsets that overflow `off_t` fail instead of wrapping.
- `fgetws` with a negative size fails with `EINVAL`.
- `pclose` of a stream `popen` did not open fails with `EINVAL`.
- `fmemopen` with size zero never writes to the buffer.
- Writing to the standard input stream fails instead of calling a null
  function.

## Formatted output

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
The same module proves the mode string flags and the `size*count` check.
`buffer_math.rs`, `lines_math.rs` and `seek_math.rs` prove the moves of the
stream cursors: a read or pushback stays inside its window, a partial write
leaves exactly the unwritten bytes, a line window stops after the delimiter
and a logical position accounts for unread and pending bytes. The stream code
that applies these results to raw memory, the lifetime of a `FILE`, system
calls and locking are outside the machine-checked scope.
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

`tests/aarch64/stdio/run.py` compares random sequences of stream operations
with musl: results, errno, stream state, descriptor offsets, callbacks and
the bytes written at exit.

The extended format grammar checks literal, flag, length and conversion
decisions, GP save-area cursor advancement and bit-exact narrowing.
A second C test compares 165,648 formatted bytes across stack destinations,
allocated results and pipes. The ownership plan for an allocated result
requires the second pass to match the planned size. There is also a
caller-ABI negative for a malformed GP cursor.
