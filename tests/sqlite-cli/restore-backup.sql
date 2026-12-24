.bail on
.mode list
.separator |
.restore backup.db
SELECT 'backup-restore',count(*),sum(score) FROM books;
SELECT 'quick',quick_check FROM pragma_quick_check;
