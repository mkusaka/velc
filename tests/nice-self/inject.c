#define _GNU_SOURCE 1
#include <errno.h>
#include <inttypes.h>
#include <limits.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <sys/resource.h>
#include <sys/syscall.h>
#include <unistd.h>
#define C(p) do { if(!(p)){fprintf(stderr,"fixture line %d errno %d\n",__LINE__,errno);_Exit(94);} } while(0)
static int old,query_errno,set_errno,queries,sets,requested;
static uint64_t checksum=UINT64_C(0xcbf29ce484222325);
static unsigned count;
int __wrap_getpriority(int which,id_t who)
{
    C(which==PRIO_PROCESS&&who==0);
    ++queries;
    if(query_errno)errno=query_errno;
    return old;
}
int __wrap_setpriority(int which,id_t who,int value)
{
    C(which==PRIO_PROCESS&&who==0);
    ++sets;requested=value;
    if(set_errno){errno=set_errno;return -1;}
    return 0;
}
struct bpf {uint16_t code; uint8_t jt,jf; uint32_t k;};
struct prog {unsigned short len;struct bpf *filter;};
static int install_test_guard(void)
{
    struct bpf f[]={
        {0x20,0,0,0},
        {0x15,0,1,SYS_setpriority},{0x06,0,0,0x00030000},
        {0x15,0,1,SYS_getpriority},{0x06,0,0,0x00030000},
        {0x06,0,0,0x7fff0000}
    };
    struct prog p={(unsigned short)(sizeof(f)/sizeof(f[0])),f};
    return syscall(SYS_prctl,38,1,0,0,0)==0 && syscall(SYS_seccomp,1,0,&p)==0;
}
static void one(int inc,int observed,int ge,int se)
{
    old=observed;query_errno=ge;set_errno=se;queries=sets=0;requested=INT_MAX;
    errno=E2BIG;
    const int r=nice(inc),e=errno;
    const int want_query=inc>=-39 && inc<=39;
    int64_t want=(int64_t)inc+(want_query?observed:0);
    if(want< -20)want=-20;
    if(want>19)want=19;
    const int expected_errno=se?(se==EACCES?EPERM:se):(want_query&&ge?ge:E2BIG);
    C(queries==want_query&&sets==1&&requested==want&&e==expected_errno);
    C(r==(se?-1:(int)want));
    checksum^=(uint64_t)(unsigned)(r+20);checksum*=UINT64_C(1099511628211);
    checksum^=(uint64_t)e;checksum*=UINT64_C(1099511628211);
    ++count;
}
int main(void)
{
    if(!install_test_guard()){puts("private scheduler syscall guard denied: not executed");return 77;}
    const int errors[]={0,EACCES,EPERM,EINVAL,ENOSYS};
    for(int inc=-45;inc<=45;++inc)
        for(int base=-20;base<=19;++base)
            for(unsigned e=0;e<sizeof(errors)/sizeof(*errors);++e)one(inc,base,0,errors[e]);
    for(int inc=-41;inc<=41;++inc) one(inc,-1,ENOSYS,0);
    one(INT_MAX,-20,0,0);one(INT_MIN,19,0,0);
    one(INT_MAX,19,0,EACCES);one(INT_MIN,-20,0,EPERM);
    printf("injected own PID only: %u cases, clamp/query/errno digest %016" PRIx64 "\n",count,checksum);
    return 0;
}
