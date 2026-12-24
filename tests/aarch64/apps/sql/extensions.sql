create virtual table f using fts5(title, body, tokenize='porter unicode61');
with recursive n(i) as (select 1 union all select i+1 from n where i<4000)
insert into f select 'doc '||i, 'running '||(i%17)||' foxes jumped '||hex(i*7919)||' Ünïcode straße '||char(0x3042+i%80) from n;
select count(*) from f where f match 'jump AND fox'; select rowid, highlight(f,0,'[',']') from f where f match 'title:42';
select rowid, printf('%.12f', bm25(f)) from f where f match '"3 fox"' order by rank limit 5;
insert into f(f) values('integrity-check'); insert into f(f) values('optimize');
create virtual table r using rtree(id, x0, x1, y0, y1);
with recursive n(i) as (select 1 union all select i+1 from n where i<5000)
insert into r select i, sin(i)*100, sin(i)*100+1, cos(i)*100, cos(i)*100+1 from n;
select count(*), sum(id) from r where x0>10 and x1<50 and y0>-20 and y1<20; select rtreecheck('r');
select json_extract('{"a":[1,2.5,{"b":"c\u00e9"}]}','$.a[2].b'), json_group_array(value) from json_each('[3,1,"x",null,1e3]');
select key, value, type from json_tree('{"k":[true,{"z":-0.0}],"m":1.0e+2}'); select jsonb('{"a":1}') is not null;
select geopoly_area('[[0,0],[1,0],[1,1],[0,1],[0,0]]'), geopoly_json(geopoly_ccw('[[0,0],[0,1],[1,1],[1,0],[0,0]]'));
create trigger tr after insert on r begin select raise(abort,'stop'); end; select upper('ß é a'), lower('ÀB'), unicode('😀'), length('😀é');
pragma threads=3; create table s as select value v from generate_series(1,200000); select count(distinct v*7919%65537) from s;
select sum(v) from (select v from s order by v*7919%65537, v desc limit 1000); create index sv on s(v*7919%65537); pragma integrity_check;
