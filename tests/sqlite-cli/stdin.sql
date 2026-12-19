.bail on
.mode list
.separator |
PRAGMA foreign_keys=ON;
PRAGMA journal_mode=WAL;
PRAGMA synchronous=FULL;
CREATE TABLE books(id INTEGER PRIMARY KEY,name TEXT NOT NULL UNIQUE,score INTEGER NOT NULL DEFAULT 3,note BLOB);
CREATE INDEX books_score ON books(score);
BEGIN IMMEDIATE;
INSERT INTO books VALUES(1,'alpha',4,x'0001FF'),(2,'bravo',8,x'7F'),(3,'c''s',15,x'8000');
SAVEPOINT rescue;
UPDATE books SET score=999 WHERE id=2;
ROLLBACK TO rescue;
RELEASE rescue;
COMMIT;
SELECT 'ledger',count(*),sum(score) FROM books;
SELECT 'index',id,quote(name),hex(note) FROM books INDEXED BY books_score WHERE score>=8 ORDER BY score;
SELECT 'quick', quick_check FROM pragma_quick_check;
.backup backup.db
.output dump.sql
.dump
.output stdout
PRAGMA wal_checkpoint(TRUNCATE);
