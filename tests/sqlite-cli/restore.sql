.bail on
.mode list
.separator |
.read dump.sql
SELECT 'restore',count(*),sum(score) FROM books;
SELECT 'quick',quick_check FROM pragma_quick_check;
