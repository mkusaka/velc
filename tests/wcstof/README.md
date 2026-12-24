# Native wide-input floating conversion
Linux x86-64 SysV wcstof, wcstod and wcstold use the same exact-integer
and pinned x87 compatibility engines as the narrow family. The pinned
musl 1.2.6 supplies three strong exports and no _l variants for this
family. wcstold returns a real m80 payload through ST0, without casting
through binary64.

No temporary array proportional to input length is allocated, on stack
or heap. A native wcslen establishes the caller's terminated extent;
the parser and binary80 decimal threshold read the original wchar_t
window using a checked projected byte at each index. Leading iswspace
is evaluated in the thread's actual supported locale. Pinned musl scans
one byte per original wchar_t: high values map to an ASCII non-token
sentinel, and representable signed negative wchar_t use the pinned
unsigned-byte conversion. Both built-ins use a period radix. End pointers
remain aligned in the original wide string, and no conversion returns
the original pointer rather than the whitespace-trimmed position.
Malformed f128 values, arbitrary locale radix and stateful locale
extensions, _l variants, or an architecture other than Linux x86-64
are not claimed.

Verus checks the real projected source byte, maximal keyword and
exponent spans with saturation, and checked wide end computation.
Existing exact arithmetic proofs are reused; native locale lookup,
C pointer extent, hardware fenv and x87 staging remain explicit trust
boundaries. The default strictly compares to locked musl across both
built-ins, rounding modes, bits/flags/errno/endptr and lexical cases.
The opt-in mathematical policy is independently checked using exact
rational oracle data, including extreme inputs. The pinned library may
intentionally differ from that independent oracle; these policies are
not conflated. Both are tested via static and own PIE and on 16 KiB
guarded pthread stacks with over 22,000 input code units. The full
mathematical oracle does not prove the default x87 pipeline.
