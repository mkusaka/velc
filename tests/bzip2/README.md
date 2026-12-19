# Native stock bzip2 1.0.8

Unmodified [bzip2 1.0.8](https://sourceware.org/pub/bzip2/bzip2-1.0.8.tar.gz)
is pinned as an archive and by compiled source/header file, preserving its
original LICENSE (Julian R Seward, 1996–2019). The source and resulting
binaries are not vendored. The acquisition script requires the archive hash
before unpacking, and the gate checks the individual inputs before compiling.

The eight stock C files compile with the velc SDK and the stock Unix
large-file flag. Identical SDK objects execute against musl static and own
interpreter, and velc static and own interpreter with no host C library.
A deterministic 1,777,777-byte local fixture crosses the highest compression
level block boundary. Tests cover pipe/file compression, byte-exact streams,
small-memory decompression of concatenated streams, full roundtrips,
permission/mtime retention and both truncated and bad CRC integrity errors.
Each executable also runs the pinned, unchanged upstream Makefile test
recipes against its three shipped sample pairs, both compression and
decompression. Runtime uses private files and standard streams. This is not a full
upstream test-suite or performance claim.
