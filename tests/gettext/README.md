Nine native libintl front ends. A named locale selects
DIR/LANGUAGE_TERRITORY@MODIFIER/CATEGORY/DOMAIN.mo with musl's order of less
specific names; tests/aarch64/locale compares that search with musl. This
directory covers the C/POSIX/C.UTF-8 set. As in pinned musl, C and POSIX have no locale map, and the
built-in C.UTF-8 map is only installed for LC_CTYPE. Consequently
gettext/dgettext/ngettext/dngettext (LC_MESSAGES) return the original
message or English singular/plural input. This is not a translation
stubber: explicit dcgettext/dcngettext in C.UTF-8 LC_CTYPE perform a
real bound-directory read of C/LC_CTYPE/<domain>.mo, select a GNU MO
translation and evaluate Plural-Forms. Both endian variants are supported,
for bounded ordinary files, sorted revision-zero tables, and UTF-8.
LANGUAGE, recoding, headers outside the supported GNU plural subset,
and catalog replacement/reload after success are not supported.

Catalogs are loaded on demand only under a caller-selected binding.
No default directory search or network access occurs. Inputs are bounded to regular files up to 16 MiB;
translation pointers reference preserved immutable bytes. Binding paths
and cached successful catalogs remain alive for process lifetime.
textdomain matches the pinned stable domain-buffer address across
updates; callers must not mutate returned pointers or assume
unsynchronized lifetime of the previous domain text during a write.
The single lock separates catalog state updates; fork while a different
thread owns this lock is not validated.

Verus checks actual table extents, index and string windows, plural
operators and selection, delivery category and fallback. File reads,
C raw extents, allocator, locking, and grammar orchestration outside
those helpers remain reviewed boundaries. The generated fixtures use
independent scripts and only invented strings in private directories.
They compare exact return bytes and errno across all public functions,
binding reactivation, positive catalog loading, pointer identity for
textdomain, active thread locale and arithmetic/conditional plurals.
