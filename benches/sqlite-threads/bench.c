#include "sqlite3.h"
#include <pthread.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <sys/resource.h>
enum { N=24000, Q=1000, TX=8, MAX_WORKERS=4 };
static pthread_barrier_t start;
struct state { sqlite3 *db; uint64_t digest; };
#define must(ok) do { if (!(ok)) { fprintf(stderr,"benchmark assertion line %d: %s\n",__LINE__,#ok); abort(); } } while (0)
static void check(int rc){must(rc==SQLITE_OK);}
static void sql(sqlite3 *db,const char*s){check(sqlite3_exec(db,s,0,0,0));}
static sqlite3_stmt *prepare(sqlite3 *db,const char*s){
    sqlite3_stmt*p=0;check(sqlite3_prepare_v2(db,s,-1,&p,0));return p;
}
static void value(struct state *s,uint64_t v){
    for(int i=0;i<8;i++){s->digest=(s->digest^(v&255))*1099511628211ull;v>>=8;}
}
static void *worker(void *v){
    struct state *s=v;
    int status=pthread_barrier_wait(&start);
    must(status==0||status==PTHREAD_BARRIER_SERIAL_THREAD);
    s->digest=14695981039346656037ull;
    check(sqlite3_open(":memory:",&s->db));
    sqlite3 *db=s->db;
    sql(db,"PRAGMA temp_store=MEMORY; CREATE TABLE t(id INTEGER PRIMARY KEY,k INTEGER NOT NULL,v INTEGER NOT NULL);");
    sqlite3_stmt *p=prepare(db,"INSERT INTO t VALUES(?,?,?)");
    for(int t=0;t<TX;t++){
        sql(db,"BEGIN");
        for(int i=(N/TX)*t;i<(N/TX)*(t+1);i++){
            check(sqlite3_bind_int(p,1,i));
            check(sqlite3_bind_int(p,2,(i*73)%4093));
            check(sqlite3_bind_int(p,3,(i*127+31)%100003));
            must(sqlite3_step(p)==SQLITE_DONE);
            check(sqlite3_reset(p));
        }
        sql(db,"COMMIT");
    }
    check(sqlite3_finalize(p));
    sql(db,"CREATE INDEX by_k ON t(k)");
    p=prepare(db,"SELECT id,v FROM t INDEXED BY by_k WHERE k=? ORDER BY id");
    for(int i=0;i<Q;i++){
        check(sqlite3_bind_int(p,1,(i*199)%4093));
        int rc,n=0;
        while((rc=sqlite3_step(p))==SQLITE_ROW){
            value(s,sqlite3_column_int64(p,0));
            value(s,sqlite3_column_int64(p,1));
            n++;
        }
        must(rc==SQLITE_DONE&&(n==5||n==6));
        value(s,n);
        check(sqlite3_reset(p));
    }
    check(sqlite3_finalize(p));
    p=prepare(db,"SELECT k%97,count(*),sum(v) FROM t GROUP BY k%97 ORDER BY k%97");
    int rc,rows=0,count=0;
    while((rc=sqlite3_step(p))==SQLITE_ROW){
        for(int i=0;i<3;i++)value(s,sqlite3_column_int64(p,i));
        count+=sqlite3_column_int(p,1);rows++;
    }
    must(rc==SQLITE_DONE&&rows==97&&count==N);
    check(sqlite3_finalize(p));check(sqlite3_close(db));
    return v;
}
int main(int argc,char **argv){
    if(argc!=2 || (argv[1][0]!='1'&&argv[1][0]!='4') || argv[1][1])return 1;
    unsigned n=(unsigned)(argv[1][0]-'0');
    struct rlimit as_limit;
    must(getrlimit(RLIMIT_AS,&as_limit)==0);
    if(as_limit.rlim_cur>512ul*1024*1024){
        as_limit.rlim_cur=512ul*1024*1024;
        must(setrlimit(RLIMIT_AS,&as_limit)==0);
    }
    must(sqlite3_libversion_number()==3050004&&sqlite3_threadsafe());
    must(pthread_barrier_init(&start,NULL,n+1)==0);
    pthread_attr_t a;
    must(pthread_attr_init(&a)==0);
    must(pthread_attr_setstacksize(&a,512*1024)==0);
    pthread_t threads[MAX_WORKERS];
    struct state state[MAX_WORKERS];
    for(unsigned i=0;i<n;i++)must(pthread_create(&threads[i],&a,worker,&state[i])==0);
    must(pthread_attr_destroy(&a)==0);
    int status=pthread_barrier_wait(&start);
    must(status==0||status==PTHREAD_BARRIER_SERIAL_THREAD);
    for(unsigned i=0;i<n;i++){
        void *r=NULL;
        must(pthread_join(threads[i],&r)==0&&r==&state[i]);
        printf("%016llx\n",(unsigned long long)state[i].digest);
    }
    must(pthread_barrier_destroy(&start)==0);
    return 0;
}
