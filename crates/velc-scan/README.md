# Static narrow floating scanf: binary32 and binary64
The existing SysV scanner uses the same bounded arithmetic object as strtof/strtod.
Strict scanf parsing rejects incomplete exponents, incomplete INFINITY and NAN
payloads, and an unfulfilled hex prefix instead of falling back to a shorter
numeric prefix. Width applies after input-space consumption. Failed fields
do not write the destination or advance to a subsequent format directive.

%x etc. are unchanged; %a/%A/%e/%E/%f/%F/%g/%G without a modifier write binary32
and with l write binary64. Suppression still scans and raises intermediate
exceptions, without creating a destination cast. A verified checked cursor
adapter rejects a failed or out-of-window parse. %Lf (binary80 data),
wide scanning, stream scanning, positional arguments, dynamic locales, and
allocation modifiers are not implemented and are not treated as success.
If a typed destination is not valid/aligned for the conversion the C call
does not meet the applicable contract.

Validated native pinned musl v1.2.6: 9,120 matching records (return, %n,
destination bits/canary, errno, fenv), guarded NUL at page boundary, four
rounding modes, destination and suppressed conversions, wrap/width,
incomplete decimal and hex exponent, incomplete INF/NAN forms, and exact
and inexact range edges. Native pinned libc-test functional/sscanf passes.
Original strtod/strtof gates still pass 158,336 pinned reference API tuples
and 158,192 independent exact rational bit results. This is a finite
compatibility test, not a proof of every x87 reference intermediate.
Native x87 trap configuration outside normal masked rounding is unverified.

Verus --no-cheating: scanner 15 verified, parser 23 verified. Ordinary code
objects are byte-identical to verified outputs; lint -D warnings clean.
Direct parser contract under Verus covers bounded maximal case-insensitive
prefix, incomplete signed exponent/INF decisions, division-by-five digit
reconstruction in the exact-range flag path, suppression flag-selection,
and checked end cursor. Both concrete contract mutations are rejected.
The existing raw-C pointer, typed store, va_list projection, floating
register/fenv hardware, lexical/format control-flow composition and Big
integer refinement obligations remain upstream trust boundaries.

Stage without editing primary: python3 stage.py /path/to/repo /new/work/dir
Then git apply --check /new/work/dir/integration.patch, review, apply, and
make scanf-float-parity strtod-parity. The integration gate strictly
compares the verified components to the actual archive members and rejects
unresolved symbols or a fallback dynamic loader. Refresh reviewed.json
only after inspecting changed boundaries; stage.py does not approve them.
