#define _GNU_SOURCE
#include <errno.h>
#include <pthread.h>
#include <sched.h>
#include <stdatomic.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/syscall.h>
#include <unistd.h>

#define CHECK(a) do { if (!(a)) {fprintf(stderr,"affinity-read:%d\n",__LINE__);_Exit(93);} } while (0)
struct job {pthread_t parent; pid_t parent_tid; atomic_int child_tid, release;};
enum { CAP=512, RED=32 };
struct box {unsigned char left[RED]; _Alignas(cpu_set_t) unsigned char bytes[CAP]; unsigned char right[RED];};
static unsigned char seed(int who) {return (unsigned char)(0x5a+who);}
static void same(pthread_t target,pid_t tid,pid_t sched_pid,int who) {
    static const size_t widths[]={0,1,8,16,32,64,128,512};
    for(size_t i=0;i<sizeof widths/sizeof *widths;i++) {
        size_t n=widths[i];
        struct box raw,pth,sch; const unsigned char mark=seed(who);
        memset(&raw,mark,sizeof raw);memset(&pth,mark,sizeof pth);memset(&sch,mark,sizeof sch);
        errno=0;
        long k=syscall(SYS_sched_getaffinity,tid,n,raw.bytes);
        const int expect=errno;
        // No state changes and no targets outside this fixture.
        if(k<0) CHECK(k==-1 && expect==EINVAL);
        else {
            CHECK(expect==0 && k>0 && (unsigned long)k<=n);
            for(size_t j=(size_t)k;j<n;j++) CHECK(raw.bytes[j]==mark);
            memset(raw.bytes+k,0,n-(size_t)k);
        }
        errno=ERANGE;
        int p=pthread_getaffinity_np(target,n,(cpu_set_t*)pth.bytes);
        CHECK(p==(k<0?expect:0) && errno==ERANGE);
        errno=ERANGE;
        int s=sched_getaffinity(sched_pid,n,(cpu_set_t*)sch.bytes);
        CHECK(s==(k<0?-1:0) && errno==(k<0?expect:ERANGE));
        CHECK(memcmp(raw.bytes,pth.bytes,CAP)==0 && memcmp(raw.bytes,sch.bytes,CAP)==0);
        for(size_t j=0;j<RED;j++) CHECK(pth.left[j]==mark && pth.right[j]==mark && sch.left[j]==mark && sch.right[j]==mark);
        for(size_t j=n;j<CAP;j++) CHECK(pth.bytes[j]==mark && sch.bytes[j]==mark);
        // Log only the length/result classification; no CPU IDs or mask contents.
        printf("owner=%d length=%zu kernel=%ld pthread=%d sched=%d\n",who,n,k,p,s);
    }
}
static void *work(void *p) {
    struct job *j=p; pid_t tid=gettid();CHECK(tid>0);
    same(pthread_self(),tid,0,1);
    same(j->parent,j->parent_tid,j->parent_tid,2);
    atomic_store(&j->child_tid,tid);
    while(!atomic_load(&j->release)) sched_yield();
    return j;
}
int main(void) {
    struct job j={.parent=pthread_self(),.parent_tid=gettid()};CHECK(j.parent_tid>0);
    same(j.parent,j.parent_tid,0,0);
    pthread_t t;CHECK(pthread_create(&t,NULL,work,&j)==0);
    int tid;
    while(!(tid=atomic_load(&j.child_tid))) sched_yield();
    CHECK(tid!=j.parent_tid);
    same(t,tid,tid,3);
    atomic_store(&j.release,1);
    void *out=NULL;CHECK(pthread_join(t,&out)==0 && out==&j);
    return 0;
}
