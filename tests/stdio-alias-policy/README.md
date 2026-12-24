# Opt-in musl 1.2.6 non-character stdio aliases

The compiler configuration `velc_stdio_aliases_musl126` changes exactly
nine weak ELF names in the native stdio member. In this configuration,
clearerr_unlocked, feof_unlocked, ferror_unlocked, fflush_unlocked,
fgets_unlocked, fileno_unlocked, fputs_unlocked, fread_unlocked, and
fwrite_unlocked share the entry addresses of the corresponding ordinary
functions. They therefore take the same locks as those ordinary entry
points. This is a semantic configuration, not just differently reported
symbol metadata. It is not enabled by default and is independent of the
narrowly named optional getdelim-musl126 policy.

The aliases do not change the locks of character-level operations:
fgetc_unlocked/getc_unlocked and fputc_unlocked/putc_unlocked still
share their real unlocked bodies, and the getchar/putchar unlocked
entries also stay raw. Existing _IO_* aliases retain their intended
targets; the two _IO status aliases consequently join the respective
three-name co-address groups only in this new mode. There is no new
public export, foreign FILE-layout or symbol-version compatibility claim.

Run `bash tests/stdio-alias-policy/check.sh CORE MUSL_PREFIX standard`
on standard/getdelim-only builds, and the same command ending with
`aliases` on the compiled alias-only or combined build. The gate checks
ELF addresses/bindings in the archive and owned DSO, and checks the
function pointers and stream effects in musl static, velc static, velc
owned PIE and the same PIE interpreted by pinned musl. The source uses
only fixture-owned streams and a single caller's own recursive lock;
it intentionally does not construct an inter-thread wait. Default
objects are not affected when the opt-in cfg is absent.
