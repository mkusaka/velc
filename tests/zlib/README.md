Uses the pinned upstream archive source and private build products, never a
system libz or a runtime dependency. Seventeen original source objects are
compiled once with the candidate C SDK; depfiles reject ambient headers.
The original upstream example and minigzip execute as independent static
musl/velc files and as identical PIE files swapping the interpreter. Those
PIE files contain the original zlib archive and require only libc.so. A
separate test loads the actual distinct libz.so.1 via dlopen, resolves its
native functions, checks the file identity of compress2, and exercises all
ten compression levels. This does not implement automatic startup resolution
of general non-libc DT_NEEDED entries.
