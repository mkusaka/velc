#define _GNU_SOURCE 1
#include <errno.h>
#include <inttypes.h>
#include <limits.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <sys/resource.h>
#include <sys/syscall.h>
#include <ulimit.h>
#include <unistd.h>
#define C(p) do { if(!(p)){fprintf(stderr,"fixture line %d errno %d\n",__LINE__,errno);_Exit(94);} } while(0)
static struct rlimit supplied,requested;
static unsigned gets,sets,count;
static int geterr,seterr;
static uint64_t digest=UINT64_C(0xcbf29ce484222325);
int __wrap_getrlimit(int resource,struct rlimit *p)
{
    C(resource==RLIMIT_FSIZE&&p);
    ++gets;
    if(geterr){errno=geterr;return -1;}
    *p=supplied;return 0;
}
int __wrap_setrlimit(int resource,const struct rlimit *p)
{
    C(resource==RLIMIT_FSIZE&&p);
    ++sets;requested=*p;
    if(seterr){errno=seterr;return -1;}
    return 0;
}
struct bpf {uint16_t code; uint8_t jt,jf; uint32_t k;};
struct prog {unsigned short len;struct bpf *filter;};
#define DENY(n) {0x15,0,1,n},{0x06,0,0,0x00030000}
static int install_test_guard(void)
{
    struct bpf f[]={
        {0x20,0,0,0},DENY(SYS_getrlimit),DENY(SYS_setrlimit),DENY(SYS_prlimit64),{0x06,0,0,0x7fff0000}
    };
    struct prog p={(unsigned short)(sizeof(f)/sizeof(f[0])),f};
    return syscall(SYS_prctl,38,1,0,0,0)==0 && syscall(SYS_seccomp,1,0,&p)==0;
}
static void get_case(int cmd,uint64_t soft,uint64_t hard)
{
    supplied=(struct rlimit){soft,hard};gets=sets=0;errno=79;
    long r=ulimit(cmd);
    C(r==(long)(soft/512)&&errno==79&&gets==1&&sets==0);
    ++count;digest^=(uint64_t)r;digest*=UINT64_C(1099511628211);
}
static void set_case(long value,uint64_t hard,int fail)
{
    supplied=(struct rlimit){0xaaaa,hard};gets=sets=0;seterr=fail;errno=79;
    const uint64_t bytes=512ULL*(uint64_t)value;
    long r=ulimit(UL_SETFSIZE,value);
    const int e=errno;
    C(r==(fail?-1:(long)(bytes/512))&&e==(fail?fail:79));
    C(gets==1&&sets==1&&requested.rlim_cur==bytes&&requested.rlim_max==hard);
    ++count;digest^=bytes;digest*=UINT64_C(1099511628211);
}
int main(int argc,char **argv)
{
    (void)argv;
    if(!install_test_guard()){puts("private resource-syscall guard denied: not executed");return 77;}
    if(argc>1){
        // velc-only test: pinned musl may use untouched storage after a
        // getrlimit error. Do not execute its undefined path as an oracle.
        geterr=EIO;gets=sets=0;errno=0;
        C(ulimit(UL_GETFSIZE)==-1&&errno==EIO&&gets==1&&sets==0);
        gets=sets=0;errno=0;
        C(ulimit(UL_SETFSIZE,9L)==-1&&errno==EIO&&gets==1&&sets==0);
        puts("velc fail-closed getrlimit fault: no setter or uninitialized read");
        return 0;
    }
    const uint64_t caps[]={0,1,511,512,513,UINT64_MAX-1,UINT64_MAX};
    const long values[]={LONG_MIN,LONG_MIN+1,LONG_MAX,LONG_MAX-1,
        -(1L<<55)-1,-(1L<<55),-(1L<<55)+1,-1,0,1,(1L<<55)-1,1L<<55,(1L<<55)+1};
    const int commands[]={INT_MIN,-1,0,UL_GETFSIZE,3,INT_MAX};
    const int errors[]={0,EINVAL,EACCES,EPERM,ENOMEM};
    for(unsigned i=0;i<sizeof(caps)/sizeof(*caps);++i){
        for(unsigned c=0;c<sizeof(commands)/sizeof(*commands);++c)
            get_case(commands[c],caps[i],caps[(i+1)%7]);
        for(unsigned j=0;j<sizeof(values)/sizeof(*values);++j)
            for(unsigned e=0;e<sizeof(errors)/sizeof(*errors);++e)set_case(values[j],caps[i],errors[e]);
    }
    uint64_t l=UINT64_C(0xcafef00deedc0ffe);
    for(unsigned i=0;i<4096;++i){
        l=l*UINT64_C(6364136223846793005)+1;
        long signed_bits=(long)((l>>1)^((uint64_t)-(int64_t)(l&1)));
        set_case(signed_bits,~l,errors[i%5]);
    }
    printf("injected resource mapping: %u exact cases, digest %016" PRIx64 "\n",count,digest);
    return 0;
}
