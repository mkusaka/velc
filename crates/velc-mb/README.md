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
src/translate.rs, so programs without locales do not link this module.
tests/aarch64/locale compares names, files and catalogues with musl. NULL-state conversion
uses distinct static states and requires caller serialization.

Run `make check` to exercise 9,892,625 multibyte observations and
268,854 wide-string cases under the two static profiles. Each case uses
the same C object against the candidate and pinned musl. The state
layout and declarations are also checked in `make sdk`.

Machine-checked parts include the actual legal UTF-8 start and
continuation range decisions, decoded scalar/accumulator arithmetic,
partial-state step and bit packing, and encoder output byte equations; C code-unit
conversion substitutions are also verified. Lifetime and raw pointer
loads/stores, surrounding loops, TLS errno ownership
and locale orchestration are tested or trusted, not covered by a
complete C API proof. Continuations are counted for the current call.

For the verified C11 unit this includes explicit supplementary split/join and
32-bit UTF-8 state masks. The raw pointer loop and FFI are not whole-program
proofs. The release fixture compares every one of the 1,112,064 legal Unicode
scalars at every input byte split, full possible two-byte inputs, null/empty
input, pending surrogates, initial errno and untouched reserved state bytes.
Both c16rtomb and mbrtoc16 maintain independent implicit states.
