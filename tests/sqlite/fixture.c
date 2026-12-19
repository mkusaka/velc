#define _POSIX_C_SOURCE 200809L
#include "sqlite3.h"
#include <errno.h>
#include <fcntl.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
#include <unistd.h>

static void require(int yes,const char *what) {
    if(!yes){fprintf(stderr,"bad invariant: %s (errno %d)\n",what,errno);exit(1);}
}
static void ok(sqlite3 *db,int status,const char *what) {
    if(status!=SQLITE_OK){fprintf(stderr,"%s: %d %s (errno %d)\n",what,status,db?sqlite3_errmsg(db):"",errno);exit(1);}
}
static void sql(sqlite3 *db,const char *s){ok(db,sqlite3_exec(db,s,0,0,0),s);}
static sqlite3_int64 one(sqlite3 *db,const char *s) {
    sqlite3_stmt *st=0;
    ok(db,sqlite3_prepare_v2(db,s,-1,&st,0),s);
    require(sqlite3_step(st)==SQLITE_ROW,s);
    sqlite3_int64 n=sqlite3_column_int64(st,0);
    require(sqlite3_step(st)==SQLITE_DONE,s);
    ok(db,sqlite3_finalize(st),s);
    return n;
}
static void word(sqlite3 *db,const char *s,const char *expected) {
    sqlite3_stmt *st=0;
    ok(db,sqlite3_prepare_v2(db,s,-1,&st,0),s);
    require(sqlite3_step(st)==SQLITE_ROW,s);
    const unsigned char *v=sqlite3_column_text(st,0);
    require(v&&strcmp((const char *)v,expected)==0,s);
    require(sqlite3_step(st)==SQLITE_DONE,s);
    ok(db,sqlite3_finalize(st),s);
}
static void open_db(const char *path,sqlite3 **db,int flags){
    ok(NULL,sqlite3_open_v2(path,db,flags,0),path);
    sqlite3_extended_result_codes(*db,1);
}
static void seed(sqlite3 *db) {
    sql(db,"PRAGMA foreign_keys=ON;"
           "CREATE TABLE book(k INTEGER PRIMARY KEY,name TEXT NOT NULL UNIQUE, n INTEGER, payload BLOB);"
           "CREATE INDEX book_n ON book(n);BEGIN IMMEDIATE;");
    sqlite3_stmt *ins=0;
    ok(db,sqlite3_prepare_v3(db,"INSERT INTO book VALUES(?1,?2,?3,zeroblob(8))",-1,SQLITE_PREPARE_PERSISTENT,&ins,0),"prepare insert");
    for(int i=1;i<=250;++i){
        char text[24];
        require(snprintf(text,sizeof text,"item-%03d",i)==8,"render name");
        ok(db,sqlite3_bind_int(ins,1,i),"bind id");
        ok(db,sqlite3_bind_text(ins,2,text,-1,SQLITE_TRANSIENT),"bind text");
        ok(db,sqlite3_bind_int(ins,3,i*3),"bind score");
        require(sqlite3_step(ins)==SQLITE_DONE,"insert row");
        ok(db,sqlite3_reset(ins),"reset row");
    }
    ok(db,sqlite3_finalize(ins),"finalize insert");
    sql(db,"SAVEPOINT rejected; UPDATE book SET n=-1 WHERE k BETWEEN 10 AND 25;"
           "ROLLBACK TO rejected; RELEASE rejected; SAVEPOINT kept;"
           "UPDATE book SET n=1111 WHERE k=9; RELEASE kept; COMMIT;");
    sqlite3_blob *bl=0;
    ok(db,sqlite3_blob_open(db,"main","book","payload",10,1,&bl),"open blob");
    require(sqlite3_blob_bytes(bl)==8,"blob bytes");
    const unsigned char data[8]={0,1,2,3,252,253,254,255};
    ok(db,sqlite3_blob_write(bl,data,8,0),"write blob");
    unsigned char got[8]={0};
    ok(db,sqlite3_blob_read(bl,got,8,0),"read blob");
    require(memcmp(data,got,sizeof data)==0,"blob equality");
    ok(db,sqlite3_blob_close(bl),"close blob");
}
static void check_seed(sqlite3 *db) {
    require(one(db,"SELECT count(*) FROM book")==250,"row count");
    require(one(db,"SELECT sum(n) FROM book")==95209,"sum");
    require(one(db,"SELECT k FROM book INDEXED BY book_n WHERE n=1111")==9,"index result");
    require(one(db,"SELECT n FROM book WHERE name='item-010'")==30,"savepoint rollback");
    require(one(db,"SELECT json_extract('{\"x\":[6,7,8]}','$.x[1]')")==7,"stock JSON");
    require(one(db,"SELECT max(rn) FROM (SELECT row_number() OVER (ORDER BY k) AS rn FROM book)")==250,"window");
    word(db,"SELECT hex(payload) FROM book WHERE k=10","00010203FCFDFEFF");
    word(db,"PRAGMA integrity_check","ok");
}
static void serialization(void) {
    sqlite3 *mem=0,*clone=0;
    open_db(":memory:",&mem,SQLITE_OPEN_READWRITE|SQLITE_OPEN_CREATE);
    seed(mem); check_seed(mem);
    sqlite3_int64 n=0;
    unsigned char *b=sqlite3_serialize(mem,"main",&n,0);
    require(b&&n>0,"serialize");
    open_db(":memory:",&clone,SQLITE_OPEN_READWRITE|SQLITE_OPEN_CREATE);
    ok(clone,sqlite3_deserialize(clone,"main",b,n,n,SQLITE_DESERIALIZE_FREEONCLOSE|SQLITE_DESERIALIZE_READONLY),"deserialize readonly");
    check_seed(clone);
    require(sqlite3_exec(clone,"INSERT INTO book(k,name) VALUES(251,'forbidden')",0,0,0)==SQLITE_READONLY,"deserialize readonly flag");
    ok(clone,sqlite3_close(clone),"close cloned database");
    ok(mem,sqlite3_close(mem),"close memory database");
    printf("memory rows=250 sum=95209 serialization=%lld\n",(long long)n);
}
static void on_disk(const char *file) {
    int fd=open(file,O_CREAT|O_EXCL|O_WRONLY|O_CLOEXEC,0600);
    require(fd>=0&&close(fd)==0,"exclusive fixture database creation");
    sqlite3 *w=0,*reader=0;
    open_db(file,&w,SQLITE_OPEN_READWRITE);
    word(w,"PRAGMA journal_mode=WAL","wal");
    sql(w,"PRAGMA synchronous=FULL; PRAGMA wal_autocheckpoint=0;");
    seed(w);check_seed(w);
    open_db(file,&reader,SQLITE_OPEN_READWRITE);
    sql(reader,"BEGIN;");
    require(one(reader,"SELECT count(*) FROM book")==250,"reader snapshot");
    sql(w,"BEGIN IMMEDIATE; INSERT INTO book(k,name,n) VALUES(251,'new-row',17);COMMIT;");
    require(one(reader,"SELECT count(*) FROM book")==250,"reader snapshot isolation");
    sql(reader,"COMMIT;");
    require(one(reader,"SELECT count(*) FROM book")==251,"reader sees commit");
    ok(reader,sqlite3_close(reader),"close reader");
    int log=0, done=0;
    ok(w,sqlite3_wal_checkpoint_v2(w,"main",SQLITE_CHECKPOINT_TRUNCATE,&log,&done),"checkpoint");
    ok(w,sqlite3_close(w),"close writer");
    struct stat st;
    require(stat(file,&st)==0&&st.st_size>0,"durable database");
    open_db(file,&reader,SQLITE_OPEN_READONLY);
    require(one(reader,"PRAGMA mmap_size=1048576")==1048576,"read-only mmap configuration");
    require(one(reader,"SELECT count(*) FROM book")==251,"reopen count");
    require(one(reader,"SELECT sum(n) FROM book")==95226,"reopen sum");
    word(reader,"PRAGMA integrity_check","ok");
    ok(reader,sqlite3_close(reader),"close reopened database");
    require(unlink(file)==0,"remove exclusive database fixture");
    printf("wal snapshot=250/251 reopen=251 sum=95226 bytes=%lld\n",(long long)st.st_size);
}
int main(int argc,char **argv) {
    require(argc==2,"owned fixture path");
    require(sqlite3_libversion_number()==3050004,"SQLite version");
    require(sqlite3_threadsafe()==1,"default threadsafe build");
    require(!sqlite3_compileoption_used("OMIT_LOAD_EXTENSION"),"default extension surface built");
    require(!sqlite3_compileoption_used("OMIT_WAL"),"default WAL surface built");
    serialization();
    on_disk(argv[1]);
    require(sqlite3_shutdown()==SQLITE_OK,"clean shutdown");
    puts("SQLite 3.50.4 default amalgamation offline PASS");
    return 0;
}
