.bail on
.mode list
.separator |
SELECT 'reopen',count(*),sum(score) FROM books;
SELECT 'quick',quick_check FROM pragma_quick_check;
