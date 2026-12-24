#define _GNU_SOURCE
#include <errno.h>
#include <pthread.h>
#include <sched.h>
#include <stdatomic.h>
#include <stddef.h>
#include <stdint.h>
#include <string.h>
#include <unistd.h>
static _Atomic int stage;
static int child_code;
static char child_stack_address;
#define CHECK(a) do { if (!(a)) return __LINE__; } while (0)
static int stack_contains(pthread_t id,const volatile char *where,int main) {
    pthread_attr_t a;
    void *low;
    size_t size,guard,dummy;
    int detach;
    memset(&a,0xa5,sizeof a);
    if(pthread_getattr_np(id,&a) || pthread_attr_getstack(&a,&low,&size)
        || pthread_attr_getguardsize(&a,&guard) || pthread_attr_getdetachstate(&a,&detach)
        || pthread_attr_getstacksize(&a,&dummy)
        || size!=dummy || !(size>=4096)
        || (uintptr_t)where<(uintptr_t)low || (uintptr_t)where-(uintptr_t)low>=size
        || guard!=(main?0:4096) || detach!=PTHREAD_CREATE_JOINABLE) {
        static const char fail[]="stack metadata mismatch\n";
        write(2,fail,sizeof fail-1);
        return 0;
    }
    return 1;
}
static void *child(void *ignored) {
    (void)ignored;
    volatile char name_stack;
    char name[16];
    child_stack_address=0;
    if(!stack_contains(pthread_self(),&name_stack,0)) child_code=1;
    atomic_store_explicit(&stage,1,memory_order_release);
    while(atomic_load_explicit(&stage,memory_order_acquire)!=2) {}
    if(pthread_getname_np(pthread_self(),name,sizeof name)||strcmp(name,"velc-tmeta-own")) child_code=2;
    return (void*)(uintptr_t)child_code;
}
int main(void) {
    volatile char main_stack;
    char own[16], name[32], guard[15];
    struct sched_param param={0};
    cpu_set_t self, external;
    int policy=-2;
    pthread_t th;
    pthread_attr_t inputs;
    void *result;
    CHECK(stack_contains(pthread_self(),&main_stack,1));
    CHECK(!pthread_getname_np(pthread_self(),own,sizeof own));
    CHECK(!pthread_setname_np(pthread_self(),"velc-main-owned"));
    CHECK(!pthread_getname_np(pthread_self(),name,sizeof name) && !strcmp(name,"velc-main-owned"));
    CHECK(!pthread_setname_np(pthread_self(),own));
    memset(guard,'X',sizeof guard);
    errno=EDOM;
    CHECK(pthread_getname_np(pthread_self(),guard,sizeof guard)==ERANGE && errno==EDOM);
    for(size_t i=0;i<sizeof guard;i++) CHECK(guard[i]=='X');
    CHECK(pthread_setname_np(pthread_self(),"1234567890123456")==ERANGE && errno==EDOM);
    CHECK(!pthread_getschedparam(pthread_self(),&policy,&param) && policy>=0 && sched_getaffinity(0,sizeof self,&self)==0);
    CHECK(!pthread_attr_init(&inputs) && !pthread_attr_setstacksize(&inputs,131072) && !pthread_attr_setguardsize(&inputs,4096));
    CHECK(!pthread_create(&th,&inputs,child,0));
    while(atomic_load_explicit(&stage,memory_order_acquire)!=1){}
    CHECK(!pthread_setname_np(th,"velc-tmeta-own"));
    memset(name,'x',sizeof name);
    CHECK(!pthread_getname_np(th,name,sizeof name) && !strcmp(name,"velc-tmeta-own") && name[15]=='x');
    int child_policy=-2;
    struct sched_param child_param={0};
    CHECK(!pthread_getschedparam(th,&child_policy,&child_param) && child_policy==policy && child_param.sched_priority==param.sched_priority);
    memset(&external,0xa5,sizeof external);
    CHECK(!pthread_getaffinity_np(th,sizeof external,&external) && memcmp(&self,&external,sizeof self)==0);
    CHECK(pthread_getaffinity_np(th,0,&external)==EINVAL);
    atomic_store_explicit(&stage,2,memory_order_release);
    CHECK(!pthread_join(th,&result) && !result);
    static const char done[]="thread-meta: main/worker stack, name windows, policy and affinity\n";
    CHECK(write(1,done,sizeof done-1)==sizeof done-1);
    return 50;
}
