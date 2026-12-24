#define _GNU_SOURCE
#include <unistd.h>
#include <stdio.h>
#include <errno.h>
#include <pthread.h>
#include <sys/auxv.h>
#include <sys/sysinfo.h>
#include <stdint.h>
#include <stdlib.h>

#define REQ(x) do {if(!(x)){fprintf(stderr,"sysconf line %d errno %d\n",__LINE__,errno);return 1;}}while(0)
static pthread_key_t key;
static unsigned calls;
static unsigned rounds;
static char token;
static void dtor(void *p) {
    if(p!=&token || pthread_getspecific(key)!=NULL) _Exit(109);
    calls++;
    if(calls<=rounds && pthread_setspecific(key,&token)!=0) _Exit(110);
}
static void *worker(void *p) {
    (void)p;
    if(pthread_setspecific(key,&token)!=0) _Exit(111);
    return NULL;
}
int main(void) {
    static const struct {int query;long result;} expected[]={
        {_SC_TTY_NAME_MAX,32},{_SC_THREAD_DESTRUCTOR_ITERATIONS,4},{_SC_THREAD_KEYS_MAX,128},
        {_SC_XBS5_ILP32_OFF32,-1},{_SC_XBS5_ILP32_OFFBIG,-1},{_SC_XBS5_LP64_OFF64,1},{_SC_XBS5_LPBIG_OFFBIG,-1},
        {_SC_V6_ILP32_OFF32,-1},{_SC_V6_ILP32_OFFBIG,-1},{_SC_V6_LP64_OFF64,1},{_SC_V6_LPBIG_OFFBIG,-1},
        {_SC_V7_ILP32_OFF32,-1},{_SC_V7_ILP32_OFFBIG,-1},{_SC_V7_LP64_OFF64,1},{_SC_V7_LPBIG_OFFBIG,-1},
        {_SC_SEM_VALUE_MAX,2147483647L},{_SC_MQ_PRIO_MAX,32768L},{_SC_MQ_OPEN_MAX,-1},
    };
    errno=73;
    for(unsigned i=0;i<sizeof expected/sizeof *expected;i++)
        REQ(sysconf(expected[i].query)==expected[i].result && errno==73);
    const long sizes=sysconf(_SC_THREAD_KEYS_MAX);
    rounds=(unsigned)sysconf(_SC_THREAD_DESTRUCTOR_ITERATIONS);
    pthread_key_t keys[128], extra;
    REQ(sizes==128 && rounds==4);
    for(size_t i=0;i<(size_t)sizes;i++)REQ(pthread_key_create(&keys[i],dtor)==0);
    REQ(pthread_key_create(&extra,NULL)==EAGAIN && errno==73);
    key=keys[0];pthread_t th;
    REQ(!pthread_create(&th,NULL,worker,NULL) && !pthread_join(th,NULL) && calls==rounds);
    for(size_t i=0;i<(size_t)sizes;i++)REQ(!pthread_key_delete(keys[i]));

    struct sysinfo info={0};
    REQ(syscall(99,&info)==0);
    const unsigned long unit=info.mem_unit?info.mem_unit:1;
    errno=74;
    long pages=sysconf(_SC_PHYS_PAGES);
    REQ(pages>0 && (unsigned long)pages==info.totalram*unit/4096 && errno==74);
    /* Live free/cache values cannot be compared for equality between processes. */
    long avail=sysconf(_SC_AVPHYS_PAGES);
    REQ(avail>=0 && avail<=pages && errno==74);
    const unsigned long sigframe=getauxval(AT_MINSIGSTKSZ);
    const int aux_errno=errno;
    unsigned long normalized=sigframe<1024 ? 1024 : sigframe;
    errno=74;
    REQ(sysconf(_SC_MINSIGSTKSZ)==(long)(uint32_t)(normalized+1024) && errno==aux_errno);
    errno=74;
    REQ(sysconf(_SC_SIGSTKSZ)==(long)(uint32_t)(normalized+7168) && errno==aux_errno);
    REQ(sysconf(-1)==-1 && errno==EINVAL);
    puts("sysconf capacity, verified live page bounds, native 128 keys and four destructor rounds passed");
    return 104;
}
