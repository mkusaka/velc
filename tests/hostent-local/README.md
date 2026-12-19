# Private hostent layout/publish stage
No public gethostbyname, gethostbyname2_r, gethostbyname_r or DNS/NSS
resolver is added. The hidden Linux LP64 adapter accepts IPv4/IPv6 numeric
input and an optional explicitly supplied local table, reusing the current
Addr arrays and hosts parser. A null path is numeric-only. Existing
getaddrinfo retains its own local default. There is no fallback to a
local default path, network DNS, route probing, or remote lookup from the
new adapter. It is not a claim of complete legacy resolver behavior;
in particular, pinned multi-IPv6 route selection and locale-sensitive
name rules are not covered. The adapter consumes only resolved data
from the supported scalar local path.

Verus checks the live aligned layout and reserve calculation against
the conservative pinned musl capacity formula, nonoverlapping bounded
address slots, canonical alias offset and EAI-to-h_errno/return mapping.
Raw C pointer/allocation lifetimes, copies, typed stores and explicit
publication are trusted; publication and unchanged memory are exercised
by the native gate. On ERANGE only h_addrtype/h_length change, result
is null and caller buffer, other fields and h_errno remain untouched.
Success retains the actual alias[0] == h_name convention and null-
terminates both lists. EAI_SYSTEM relays saved errno and NO_RECOVERY.
No assertion is made about incidental errno on successful ordinary
parsing or error returns not using EAI_SYSTEM: the pinned numeric probe
can update it even on a later successful local name lookup.

The same C comparator object is used against the pinned public resolver
or velc's hidden static adapter. The reference file opener can open
only the generated fixture path, and its DNS-config backend is a hard
stop. Link disassembly is inspected before execution. A child-local
seccomp filter traps socket/connect/send syscall paths through both
providers. Fixtures use synthetic documentation-range literals,
name/alias/canonical identities and up to the full 48 local IPv4 records.
All eight alignments and every buffer capacity through the exact
acceptance boundary are checked, including untouched buffer space and
pointer co-addresses. The DSO audit ensures these symbols stay hidden;
the hidden helper is not executed as a public PIE entry. Three actual
proof mutations must fail before object emission. No other file,
identity, privileged action, or network service is required.
