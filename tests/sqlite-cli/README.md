# Stock SQLite CLI application probe

The official SQLite 3.50.4 portable amalgamation includes stock shell.c.
The exact two translation units (shell.c and sqlite3.c) are compiled once
with the velc SDK, no SQLite configuration defines, and linked four ways:
pinned musl static and own loader, velc static and own loader. See the
[SQLite source provenance](../sqlite/README.md).

The workload uses stdin batch scripts, private temporary database files,
and -init /dev/null with a disposable HOME containing a poison .sqliterc
to catch accidental startup reads. Covers transactions, savepoint rollback,
WAL, query/quote/blob formatting, backup and byte-checked dump, restoration
via both .read and .restore, reopen/quick_check, and deterministic SQL error
status. Does not load extensions or connect to any network service. The
portable upstream defaults do not select readline/editline integration.
No interactive TTY/terminal/history behavior or full upstream suite is tested.
