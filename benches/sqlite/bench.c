#include "sqlite3.h"
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
static sqlite3 *db;
static void sql(const char*s){if(sqlite3_exec(db,s,0,0,0)!=SQLITE_OK){fputs(sqlite3_errmsg(db),stderr);exit(2);}}
static sqlite3_stmt *prepare(const char*s){sqlite3_stmt*p=0;if(sqlite3_prepare_v2(db,s,-1,&p,0)!=SQLITE_OK)exit(3);return p;}
static void check(int rc){if(rc!=SQLITE_OK)exit(4);}
static uint64_t h=14695981039346656037ull;
static void value(uint64_t v){for(int i=0;i<8;i++){h=(h^(v&255))*1099511628211ull;v>>=8;}}
int main(void){
 if(sqlite3_libversion_number()!=3050004)return 1;
 check(sqlite3_open(":memory:",&db));
 sql("PRAGMA temp_store=MEMORY; CREATE TABLE t(id INTEGER PRIMARY KEY,k INTEGER NOT NULL,v INTEGER NOT NULL);");
 sqlite3_stmt *p=prepare("INSERT INTO t VALUES(?,?,?)");
 for(int t=0;t<16;t++){
  sql("BEGIN");
  for(int i=10000*t;i<10000*(t+1);i++){
   check(sqlite3_bind_int(p,1,i));check(sqlite3_bind_int(p,2,(i*73)%4093));check(sqlite3_bind_int(p,3,(i*127+31)%100003));
   if(sqlite3_step(p)!=SQLITE_DONE)return 5;
   check(sqlite3_reset(p));
  }
  sql("COMMIT");
 }
 check(sqlite3_finalize(p));sql("CREATE INDEX by_k ON t(k)");
 p=prepare("SELECT id,v FROM t INDEXED BY by_k WHERE k=? ORDER BY id");
 for(int i=0;i<5000;i++){
  check(sqlite3_bind_int(p,1,(i*199)%4093));int rc,n=0;
  while((rc=sqlite3_step(p))==SQLITE_ROW){value(sqlite3_column_int64(p,0));value(sqlite3_column_int64(p,1));n++;}
  if(rc!=SQLITE_DONE||n<39||n>40)return 6;
  value(n);check(sqlite3_reset(p));
 }
 check(sqlite3_finalize(p));
 p=prepare("SELECT k%97,count(*),sum(v) FROM t GROUP BY k%97 ORDER BY k%97");
 int rc,rows=0,count=0;
 while((rc=sqlite3_step(p))==SQLITE_ROW){
  for(int i=0;i<3;i++)value(sqlite3_column_int64(p,i));
  count+=sqlite3_column_int(p,1);rows++;
 }
 if(rc!=SQLITE_DONE||rows!=97||count!=160000)return 7;
 check(sqlite3_finalize(p));check(sqlite3_close(db));
 printf("%016llx\n",(unsigned long long)h);return 0;
}
