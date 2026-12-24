.bail off
pragma journal_mode=wal;
create table t(id integer primary key, a real, b text, c blob);
with recursive n(i) as (select 1 union all select i+1 from n where i<60000)
insert into t select i, i*1.1e-3+sqrt(i), printf('%08.3f|%x|%s', i/7.0, i, hex(i)), zeroblob(i%50) from n;
create index tb on t(b); create index ta on t(a desc, b);
select count(*), sum(a), avg(a), min(b), max(b), total(length(c)) from t;
select i, printf('%.17g', v) from (select id i, exp(id/10000.0)*sin(id)+ln(id)*atan2(id,3)+pow(id,0.3) v from t where id%5987=0);
select id%10 g, count(*), group_concat(id, ',') filter (where id<100), round(sum(a),6) from t group by g order by g;
select id, row_number() over w, lag(id,2,-1) over w, ntile(4) over w from t where id<13 window w as (order by b);
begin; update t set a=-a where id%3=0; savepoint s; delete from t where id>30000; rollback to s; commit;
select count(*), printf('%.10f', sum(a)) from t; pragma integrity_check;
select b from t where b like '%7777%' order by b limit 5; select b from t where b glob '*[ab]c*' order by a limit 5;
select datetime(1234567890,'unixepoch'), strftime('%Y-%j-%W %H:%M:%f', 2454936.123456), julianday('2024-02-29 12:34:56.789');
select date('2024-01-31','+1 month'), datetime('2009-02-13 23:31:30','localtime','weekday 2','start of day');
select 1e308*10, -1e308*10, 0.1+0.2, 9007199254740993, 1/3.0, 5e-324, 1.7976931348623157e308, cast('12abc' as int), '1e400'+0;
select x from (select 1 x union select 2 union all select 2) order by x; select * from missing_table; select abs(-9223372036854775808);
vacuum; reindex; analyze; select count(*) from sqlite_stat1; pragma wal_checkpoint(truncate);
attach 'other.db' as o; create table o.u as select * from t where id<200; select count(*) from o.u; detach o;
.mode json
select id, a, b from t where id<4;
.mode box
select typeof(a), typeof(b), typeof(c), quote(c) from t where id<4;
.mode csv
select 'a"b', 'c,d', null, 1.5;
.backup copy.db
.schema
