# 0306: Prove the network-order integer reads at their C entries

**2027-01-03 · Adopted**

`ns_get16` and `ns_get32` now pass the original read permission to the
same two- or four-octet decoder. The result is the unsigned big-endian
value of those initialized octets, as in musl 1.2.6 `src/network/ns_parse.c`.
The four-octet result remains an LP64 `unsigned long`, including when its
high bit is set. There is no syscall, write or iteration.

I1 shares only those byte-aligned octets. `ptr_ref` ties the array contents
and provenance to the actual input instead of lending a fresh slice whose
contract says only how long it is. Readers can share the bytes; no caller
array object type, alignment beyond a byte, or extra storage is required.
U3 erases the permission, with no change to the names or return ABI.

Trial 53332066021 rejected private specification references from public
C contracts on x86-64; make the predicates public, closed and inline.
On AArch64 the scoped job must select `net`, not the x86-64 `net_unit`.
Neither first job reached differential testing. Run 53334476059 rejected the
new empty invariant masks because the existing slice coercion and indexed
read carry default masks. Keep the existing mask scope; the entries do not
use an atomic invariant. Leave the read permissions and result claims intact.
Run 53336531346 matched every compared object and passed native tests and proof
controls; the x86-64 package gate refused the two new linker-only attributes.
List those exact names in the boundary inventory without changing the check or
refreshing integration's reviewed manifest.

Reject wrong entry results and a read one byte beyond the four-octet extent.
Run the pinned integer matrix and read-only guard fixture in native static
executables and under both interpreters with the same PIE. Check archive and
owned dynamic exports against wrong owners and require the objects to stay
identical on both targets. The existing write entries and their proofs are
unchanged.

Adopted with run 53339001623: full Verus and the refused wrong versions on both
CPUs, 196,608 records per CPU compared with pinned musl, and identical objects.
