# Multibyte fields in narrow printf
Supports ordinary and numbered %lc/%ls and pinned %C/%S spellings, on
the existing narrow buffer, stream, descriptor and allocated sinks.
Width/padding count encoded bytes; precisions never split a codepoint or
read another wchar after the exact byte budget. Both frozen C and C.UTF-8
locales use the existing native multibyte backend and its EILSEQ behavior.
The ASCII path emits its byte directly and %lc of zero contributes one NUL
byte to the output count. %ls is measured before padding or writing any
field bytes, so an unencodable wchar leaves only the prior output prefix.
A valid indexed pointer supplies a live wchar_t span with C alignment and
termination (unless the precision stops before its end). A null wide-string
pointer with nonzero precision is rejected, not dereferenced.
The proved executable subrules cover wide directive classification, ASCII
output, valid backend record lengths, measured byte and character cursor
arithmetic, precision-before-read and combined C int result admission.
The trusted boundaries are raw buffer/string provenance, selected locale
and native wctomb, and repeat-read consistency during an individual call.
No unsupported locale or full variadic memory correctness is claimed.
