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
- A cookie read callback that reports more bytes than requested is an error.
- `setvbuf` on a stream in use does not let later calls leave the buffer.
- `__freadptrinc` stops at the end of the read window.
- Offsets that overflow `off_t` fail instead of wrapping.
- `fgetws` with a negative size fails with `EINVAL`.
- `pclose` of a stream `popen` did not open fails with `EINVAL`.
- `fmemopen` with size zero never writes to the buffer.
- Writing to the standard input stream fails instead of calling a null
  function.

## What is proved

`buffer.rs` is the only code that uses the memory of a buffer. `Buffer` holds a
vstd permission for each byte, and this invariant: the memory for the next
window and the eight bytes in front of it are there; the read window
lies in memory that the stream owns, and all its bytes have a value; so does the
write window, whose pending bytes have a value; only one of the two is in use.
Verus checks it after every change. The safe functions have no precondition, so
it holds for every order of calls, also after `setvbuf` in the middle. Their
contracts say what happens to the contents: a read gives the first unread bytes,
a write adds to the pending ones, a flush offers the pending bytes and then the
caller's to the kernel, without a gap or a repetition however little it takes,
and a pushback takes all of its bytes or none.

`memstream.rs` does the same for the memory behind a stream. The bytes that an
`open_memstream` block gets are zero until something is stored there, and the
old ones survive when it grows.

Not proved is ordinary Rust above this: which function of the buffer an
operation calls and with which pointer of the C caller (`given`, `wanted`), the
storage of `getdelim`, that an operation has the lock, the lifetime of a `FILE`,
and what `__freadptr` and `fgetln` give out: a pointer into the buffer, which the
program may use until the next operation. That `send` ends is not proved either:
the kernel may take nothing for ever, and `__stdio_write` of musl goes on too.

`cached_line` and `read_line` are proved with the buffer of the stream: `fgets`
writes a string into the array of the caller and nothing behind it, with a
newline at most at its end.
[The list of assumptions](../../docs/assumptions.md#the-buffer-of-a-stream) has
the promises of the C caller, the kernel and the C functions.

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
and bounded C-string length. A format, a mode and a string are read through
`Text` of `velc_base::caller`: one promise at the entry ties the bytes to the pointer,
and each position after that is proved to be in the string.
The same module proves the mode string flags and the `size*count` check.
`lines_math.rs` and `seek_math.rs` prove that a line window stops after the
delimiter and that a logical position accounts for unread and pending bytes.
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
