# Native %Lf in string and streaming scanners
This incremental slice requires the separately staged native binary80
parser. It adds the C long-double modifier on %a/%e/%f/%g (both cases) to
the existing scanf frontends. The bounded C string view and existing
FILE Token lexer share the same native binary80 conversion. No FILE
internals, token allocation behavior, locale/stream ownership or public
scanner ABI aliases are duplicated. The ten-byte ST0 store preserves
the six bytes of adjacent SysV long-double padding. Assignment-suppressed
items consume the same lexical span without touching a destination.

The paired matrix checks both built-in locales, four rounding modes,
ten field widths, assigned and suppressed, string, memory FILE and
nonseekable pipe variants. It compares success, end and %n positions,
errno, fenv, sixteen destination bytes and remaining FILE byte. Separate
hard witnesses require the linked IEEE override to return one subnormal
unit with `ERANGE` and underflow plus inexact at the upward hexadecimal
edge. Musl and the default build return two units, preserve `errno`, and
raise only inexact. The decimal window matrix checks result bits, `%n`,
`errno`, flags and control-word preservation across the 816-digit handover
for string, stream and wide `%Lf` at PC24/53/64 in all four rounding modes.
Precisely 16 KiB
caller-supplied stack between inaccessible guard pages exercises the
real sscanf/fscanf fronts with compact and 20 KB paths under both
policies. The existing FILE token ENOMEM/size limits remain; there is no
new binary80 workspace allocation. Verified grammar admission, field
budget and post-conversion cursor checks are separate from raw C, ST0,
FILE operations and full format composition.

This is not support for wide *characters*, arbitrary positional
formats or locale module switching. The original functional/sscanf_long
8 MiB test is binary32 (%f), not evidence of %Lf compatibility.
Run make scanf80-parity and the earlier pointer/streaming checks. No
checked review hash is updated automatically.

The previous FILE negative fixture expected %Lf to be rejected; it
now checks the same long lexeme parses and leaves its following byte,
and checks allocation failure preserves the destination and the old
bounded FILE-token ENOMEM behavior. Binary32/64 paired FILE and
untouched upstream fscanf/ungetc gates continue to pass.
