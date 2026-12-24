# Native strptime: pinned C and C.UTF-8 behavior

The x86-64 LP64 parser uses actual built-in nl_langinfo words and
composite formats, the existing tzname view, and the public tm layout.
It neither changes the clock nor selects a host timezone. Tests set the
test process's TZ to UTC0. Timezone names before runtime initialization
are not part of the comparison, and this does not prove concurrent
publication of timezone or locale state.

The implementation covers numeric calendar/time and week fields, name
and AM/PM fields, pending century/two-digit year, signed offsets, epoch
lexical consumption, zone text, whitespace, literal percent, and the
pinned recursive expansions. Numeric-range width follows the implicit
digit budget rather than an explicit format width. Year widths and
whole-field %F follow the pinned buffer model. E/O modifiers fail as in
this reference. %s only consumes input, and %z requires a sign and
four digits, not a colon. Successful earlier writes persist on failure;
a failing numeric subfield can retain the rejected raw integer.

The native tests compare consumed bytes/NULL, errno, all nine integer
fields, offset, untouched zone and padding, and failure-prefix state
over C/C.UTF-8 plus near-guard NULs. The unchanged pinned libc-test
functional/strptime expects unimplemented %s calendar effects and %z
-06 support. Both executables exit 1 with the same two exact
diagnostics, reported separately, not as a passing upstream test.

Verus checks maximal digit/space spans and saturated format width,
range admission and immediate write values, exact field routing,
ASCII locale prefix folding, year state and pivot, signed zone offset,
meridiem and %F cursor projection. Raw C pointer/lifetime rules,
locale state, full recursive composition and native stores remain
trust boundaries. No allocation, no clock calls, no user profile
review pin updated. Apply only after review; run make strptime-native-parity.
