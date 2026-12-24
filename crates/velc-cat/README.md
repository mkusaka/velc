# POSIX catalog scope: native Linux x86-64

The reference is musl v1.2.6 (9fa28ece75d8a2191de7c5bb53bed224c5947417).
Catalogs must use its big-endian magic and supported set/message/string layout.
The reference's locale name, LANG/NLSPATH substitutions and stable errno behavior
are implemented for declared inputs. Absolute/direct path opening remains
available in secure mode; NLSPATH is rejected if AT_SECURE is set or unavailable.
The fixture supplies its own LANG/NLSPATH in clean child invocations and never
opens ambient catalogs. There is no make/gen catalog utility in this unit.

Unlike direct file mapping, the opened regular file is copied into a private,
read-only anonymous mapping and the owned FD is closed. File edits after open
are not reflected (safe snapshot, not exact live file-mapping effects).
Concurrent edits during acquisition are not guaranteed a coherent version; each
result is still bounds checked. Direct special files are not accepted. Header
failure is ENOENT, absent/structurally invalid record falls back with ENOMSG,
and NULL/failure handles return EBADF instead of dereferencing. Stale/forged
descriptors remain invalid C inputs. Users must not race close with lookup or
continue to use a catalog result after closing its handle.

Verus checks the actual record/table and pathname arithmetic, big endian loads,
binary-search success, result offset and NUL reachability, and secure admission.
Raw pointer/FD/mmap ownership, kernel calls, C strings, token content and sorted
lookup completeness remain outside end-to-end proof. There was no dedicated
libc-test catalog functional source. The unchanged same C object is linked
against pinned musl and the native archive separately, and the exact same PIE
swaps only selected-owned interpreters. Malformed fixtures and forced-AT_SECURE
guard are candidate-only, without targeting or evaluating the reference on
undefined inputs. The proof mutant rejects an actual record-bound change.
