# Native SQLite 3.50.4 application gate

The official unmodified [SQLite amalgamation](https://sqlite.org/2025/sqlite-amalgamation-3500400.zip)
and exact header are compiled with no feature removals or SQLite config
defines. Pinned hashes are in the gate and acquisition script.
SQLite keeps its original [public-domain notice](https://www.sqlite.org/copyright.html);
the source is separately downloaded, not vendored.

The same SDK-compiled objects link to pinned musl, velc statically, and the
velc-owned interpreter/DSO without a host C runtime. Tests use in-memory and
exclusive private file databases, prepared statements, uniqueness/index,
savepoints, BLOB reads and writes, JSON, windows, serialization,
deserialization, integrity checks, WAL snapshot isolation, checkpoint,
mmap configuration, and close/reopen. No external extensions are loaded
and no network is used at runtime. This is not the full SQLite regression
battery. Architecture is Linux x86-64.
