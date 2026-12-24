Native wide calendar formatting for the built-in C/POSIX/C.UTF-8 locale
set. The public wcsftime symbol is strong; wcsftime_l is a weak alias at
the address of __wcsftime_l. Explicit LC_TIME choice among the supported
locales leaves the built-in English names and formats unchanged. Literal
wchar values are preserved and formatted bytes use the current LC_CTYPE
conversion, matching the pinned observed boundary.

Verified helpers used by the live formatter bound output slots/termination,
select the supported year-field width and compute its sign/remaining
padding. The native existing calendar expansion, wchar numeric width
conversion, and multibyte decoder are shared; no C renderer, host libc,
or narrow output round trip is used. Raw C extents, initialized tm data,
the existing timezone runtime, interned zone pointer identity, C locale
object validity and errno TLS remain trust boundaries. The wide formatter
does not read an externally supplied zone-name pointer: only native UTC,
active timezone abbreviations and current TZif choices pass the private
identity lookup. Existing narrow strftime behavior is unchanged.

The same original C object tests guarded capacities, complete and partial
output, literal non-ASCII, width overflow, calendar conversion and errno
across both locale entry points and UTC/POSIX fixtures. No real account
time, host clock adjustments or user files are used.
