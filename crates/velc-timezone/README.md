# Linux x86-64 native timezone support

The time code uses velc-owned civil conversion, environment, filesystem,
errno and memory functions. No host libc participates.

## Supported scope

- POSIX TZ fixed offsets and explicit Julian, numeric, or month-weekday
  DST rules; real localtime and ctime including libc's legacy globals.
- TZif 1/2/3/4 files with zero leap corrections (layout from RFC 9636).
  Named zones try the standard Linux zoneinfo roots. Absolute paths and
  colon-prefixed forms work; absent TZ reads /etc/localtime without
  mutating it. No fallback to UTC for unsupported/corrupt/missing files.
- TZif binary tables include signed 32/64-bit timestamps, precise UTC
  predecessor search, and type/abbreviation validation. Uses the first
  non-DST type before the first transition and a parsed POSIX rule after
  the last transition if present. A missing/empty footer retains the last
  transition type; older musl behavior just past the last transition of
  some footerless files may differ. Leap-right, unrepresentable offsets,
  abbreviations longer than six ASCII bytes, relative dot-paths, and
  oversized files are refused. Finite limits: 128 KiB/file, 256 types,
  512-byte path storage and 1024 interned names.
- Historical ASCII '1' version and its widening of the unsigned legacy
  timezone global were compared against musl v1.2.6. RFC-defined NUL-byte
  v1 is decoded correctly instead of reproducing that reference's attempt
  to read an absent second header. Diagnostic behavior outside supported
  inputs intentionally may differ. Uncommon simultaneous/conflicting
  TZif transitions are rejected (strictly increasing UTC times required).
- mktime normalizes clock/month/day fields through the same civil module,
  selects an active/alternate local offset using the log or POSIX rules,
  and applies tm_isdst before resolving the resulting UTC instant.
  Ambiguous and nonexistent input times in the fixture zones match musl.
  The extreme timestamp fringe can reject a naive UTC decomposition that
  returns into range only after the offset; no broader time-range claim.

I/O uses regular-file validation, a bounded read with EINTR handling, and
double-buffered publication. Invalid file reloads cannot publish the
staging bank. Legacy process globals/static results and external concurrent
mutation of TZ are caller trust boundaries. Published abbreviations are
immutable; input pointers, FFI buffer provenance, native stat layout,
system calls, the lock, and compiler/object translation remain explicit
trust. This is a static Linux x86_64 implementation, not full timezone
database, host scheduling, or pthread behavior.

## Reproduce

Run `make check`. The test compiles one fixture object per suite and
links it separately to the candidate and reference. POSIX rules cover 26
profiles and 541,866 timestamp cases. The file/normalization tests include
seven pinned zones, synthetic v1 and malformed records, DST gaps and folds,
historical and post-2038 dates, named lookup and the local default. The
suite never changes system files. See [fixture provenance](../../THIRD_PARTY_NOTICES.md).
