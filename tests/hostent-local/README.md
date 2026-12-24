# Layout of a struct hostent from local sources

gethostbyname2_r answers literals and names of the hosts file without any
query. The fixture compares every byte of the result with the layout of the
pinned musl, for all eight alignments of the caller's buffer and for every
capacity up to and beyond the exact limit, including untouched space.
Success keeps the actual alias[0] == h_name convention and null-terminates
both lists. On ERANGE only h_addrtype and h_length change and the result is
null. An unreadable hosts file relays errno with NO_RECOVERY.

Nothing is asserted about incidental errno on success or on errors that do
not come from the system.

The same C comparator object runs against both libraries. The wrapped opener
opens only the generated file, and asking for the DNS configuration is a hard
stop. A child-local seccomp filter traps socket, connect and send. Fixtures
use documentation-range literals and up to the full 48 local IPv4 records.

Verus checks the layout and reserve calculation against the capacity formula,
nonoverlapping bounded address slots, the canonical alias offset and the
mapping from EAI codes to h_errno. Raw pointers, copies and typed stores are
trusted; the fixture exercises them.
