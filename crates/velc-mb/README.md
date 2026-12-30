# Native C/C.UTF-8 conversion

The velc static module includes standard-facing setlocale and
__ctype_get_mb_cur_max, mbrtowc/mbrlen/mbsinit, mbtowc/mblen,
wcrtomb/wctomb, the restartable whole and bounded string conversion
functions, and the nonrestartable mbstowcs/wcstombs wrappers. The C locale
matches the musl single-byte code-unit convention: bytes 0x80–0xff map
to U+DF80–U+DFFF and reverse only in that locale. UTF-8 rejects those
surrogates. mbstate_t occupies eight bytes aligned to four. The lower word now uses the pinned
musl partial UTF-8 encoding; the reserved word is untouched. The C11 uchar.h
frontends implement mbrtoc16/mbrtoc32 and c16rtomb/c32rtomb. Every valid
UTF-8 scalar and possible split is checked against pinned musl, including
raw pending words and UTF-16 surrogates. Malformed or forged mbstate_t data
is not a supported interface.

Locales follow musl 1.2.6. A category is the C locale or a named map; C and
POSIX are bytewise, and every other acceptable name selects UTF-8 and keeps
its name. An empty name reads LC_ALL, the category variable and LANG. A GNU MO
file with the locale's name in a MUSL_LOCPATH directory translates library
messages, day and month names and date formats; there is no other regional
data. Other components reach the catalogue through the weak hook in
velc-base/src/translate.rs, so programs without locales do not link this module.
tests/aarch64/locale compares names, files and catalogues with musl. NULL-state conversion
uses distinct static states and requires caller serialization.

Run `make check` to exercise 9,892,625 multibyte observations and
268,878 wide-string cases under the two static profiles. Each case uses
the same C object against the candidate and pinned musl. The state
layout and declarations are also checked in `make sdk`.

Verus checks the conversion loops and their array accesses through
`velc_base::caller`, the conversion arithmetic, and the room selected by a
null or non-null bulk destination. The x86-64 four-byte ASCII step reads
only through the first byte that is not plain and proves the values of the
four stores on success. `tests/bulk_mutants.py` checks wrong versions of
these contracts. The bulk C entries, aggregate counts and state transitions
are not proved end to end. The AArch64 vector instructions (contracted in
`wide16_aarch64.rs`), the errno slot and the current locale remain outside
these proofs. The release fixture compares every one of the 1,112,064 legal Unicode
scalars at every input byte split, full possible two-byte inputs, null/empty
input, pending surrogates, initial errno and untouched reserved state bytes.
Both c16rtomb and mbrtoc16 maintain independent implicit states.
