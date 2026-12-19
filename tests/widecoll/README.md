# Wide collation, case comparison and duplication
Native x86-64 wide collation uses pinned musl's signed wchar_t order.
For both C/POSIX and C.UTF-8, wcscoll is wcscmp by contract of this
implementation. wcsxfrm reports the original count and, if there is
a destination, copies its fitting prefix and writes one wchar NUL.
This differs deliberately from the existing narrow strxfrm: an
undersized byte destination remains untouched. Neither family claims
language-specific or arbitrary locale collation. The _l wide collation
ABI exposes weak aliases of the strong internal spellings.

Wide case compare uses the actual project's Unicode towlower tables
and follows the pinned simple character mapping, not full Unicode
case folding or collation (e.g. no multi-character expansion). The
four public compare functions are strong, and no allocation is used.
wcsdup uses the owning native allocator and checked LP64 byte size,
copies the exact terminated extent and is released with native free.

Executable proofs cover the actual transform payload/termination bounds
and raw-loop indices, signed comparison through the existing wide search
core, folded comparison/short-circuit rules, and checked owned allocation
size. C source validity/termination, alignment, destination capacity and
nonoverlap, native allocator effects, and locale handle lifetime are
caller/trust boundaries. Tests guard ordinary, zero, prefix and truncated
windows, include real contrasting Unicode case pairs, and exercise
independent allocator ENOMEM via a private subprocess's address limit.
No host implementation handles the candidate operations.
