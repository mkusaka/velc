# Linux timezone support


The time code uses velc-owned civil conversion, environment, filesystem,
errno and memory functions. No host libc participates.

## Supported scope

TZ is read as musl v1.2.6 reads it. Nothing is refused: text that does not
fit a rule ends the part it is found in, and a zone that cannot be read is UTC.

- A value is a rule when a name is followed by a sign or a digit, or is UTC or
  GMT. Names, offsets and rules are read without range checks; integers wrap
  at 32 bits. Six bytes of a name are kept.
- Every other value names a file: absolute, relative with a leading dot, or in
  the standard zoneinfo directories. A privileged process only reads the
  latter and /etc/localtime. An absent TZ means /etc/localtime.
- TZif files of any version are mapped. Leap corrections are skipped. The rule
  at the end of the file applies after the last transition. Without one the
  first type of each kind is used, including musl's unsigned reading of the
  standard offset.
- tm_zone and tzname point at two static names or into the mapped file, so
  they follow a later change of TZ as in musl.

- A time whose year does not fit into an int gives EOVERFLOW. localtime_r and
  localtime then have stored tm_isdst, tm_gmtoff and tm_zone and nothing else,
  except for a time outside of 2^31 years of 366 days, which stores nothing.
- A rule is read for a year that wraps as an int does. This shows only within a
  day of the ends of the years that a struct tm can hold.
- The seconds from the start of the year or month to the day of a rule are an
  int, which wraps, as the reference is compiled: from day 24856 or about week
  3552 on.

On load, velc checks the layout. Strictly increasing transition times,
in-range type indices and the type records are validated only in the selected
data block; when that is the 64-bit block, the 32-bit compatibility block
still has to pass the checks of its layout and of the terminator of its
abbreviations. A mapped file can still be rewritten between lookups. The UTC
lookup proof models velc's own search on those bytes; agreement with musl's
partition is guaranteed on ordered transitions in files supported by both.

Counts or indices that do not fit the checked layout or selected block are
rejected, and a month outside 1 to 12 in a rule counts as January. These
malformed cases can lead musl to read outside its data.

RFC 9636 uses a NUL version byte for version 1, which contains only one
32-bit block. Velc uses that block and the signed standard offset in its
fallback rule. Musl 1.2.6 recognizes ASCII `1` for its single-block path and
looks for a second block after a NUL version byte.

mktime normalizes clock, month and day fields through the civil module, picks
the offset for the local time, and applies tm_isdst before it computes the UTC
time. The extreme fringe can reject a time that returns into range only after
the offset.

The rule reader, the calendar arithmetic and the file layout, search and
bounds are verified. Trusted: getenv, file mapping, the lock, the public C
variables, and compiler and object translation.

## Reproduce

On AArch64 `tests/aarch64/timezone/run.py` compares 1,184 TZ values and zone
files, with 25 times and 48 wall clock times each, against musl.

Run `make check`. The test compiles one fixture object per suite and
links it separately to the candidate and reference. POSIX rules cover 26
profiles and 541,866 timestamp cases. The file/normalization tests include
seven pinned zones, synthetic v1 and malformed records, DST gaps and folds,
historical and post-2038 dates, named lookup and the local default. The
suite never changes system files. See [fixture provenance](../../THIRD_PARTY_NOTICES.md).
