#define _GNU_SOURCE
#include <pthread.h>
#include <limits.h>
#include <sched.h>
#include <stdint.h>
#include <errno.h>
#include <string.h>
_Static_assert(sizeof(pthread_attr_t)==56 && _Alignof(pthread_attr_t)==8,"attr");
_Static_assert(sizeof(pthread_condattr_t)==4 && sizeof(pthread_mutexattr_t)==4,"word");
_Static_assert(sizeof(pthread_barrierattr_t)==4 && sizeof(pthread_rwlockattr_t)==8,"word");
_Static_assert(sizeof(struct sched_param)==48 && _Alignof(struct sched_param)==8,"priority");
#define C(x,n) do { if(!(x)) return n; } while(0)
#define E(call,fail,n) do {   unsigned char snap[sizeof(a)]; memcpy(snap,&a,sizeof(a));   C((call)==(fail) && !memcmp(snap,&a,sizeof(a)) && errno==177,n); }while(0)
int main(int argc, char **argv) {
    pthread_attr_t a;
    size_t stack=1,guard=3;
    int n=19;
    unsigned char storage[4096] __attribute__((aligned(16)));
    void *ptr=(void *)storage;
    memset(&a,0xa5,sizeof(a));
    errno=177;
    C(pthread_attr_init(&a)==0 && errno==177,100);
    C(pthread_attr_getstacksize(&a,&stack)==0 && stack==(size_t)(argc==2 && !strcmp(argv[1],"default")?131072:
        argc==2 && !strcmp(argv[1],"capped")?8388608:262144),101);
    C(pthread_attr_getguardsize(&a,&guard)==0 && guard==8192,102);
    C(pthread_attr_getstack(&a,&ptr,&guard)==EINVAL && ptr==storage && guard==8192,103);
    E(pthread_attr_setstacksize(&a,2047),EINVAL,104);
    E(pthread_attr_setstacksize(&a,2048+SIZE_MAX/4+1),EINVAL,105);
    C(pthread_attr_setstacksize(&a,2048+SIZE_MAX/4)==0,106);
    C(pthread_attr_setstack(&a,storage,sizeof(storage))==0,107);
    ptr=0;stack=0;
    C(pthread_attr_getstack(&a,&ptr,&stack)==0 && ptr==storage && stack==sizeof(storage),108);
    C(pthread_attr_setstacksize(&a,65536)==0,109);
    C(pthread_attr_getstack(&a,&ptr,&stack)==EINVAL && ptr==storage && stack==sizeof(storage),110);
    C(pthread_attr_setguardsize(&a,SIZE_MAX/8)==0,111);
    E(pthread_attr_setguardsize(&a,SIZE_MAX/8+1),EINVAL,112);
    C(pthread_attr_setdetachstate(&a,PTHREAD_CREATE_DETACHED)==0 &&
      pthread_attr_getdetachstate(&a,&n)==0 && n==PTHREAD_CREATE_DETACHED,113);
    E(pthread_attr_setdetachstate(&a,-1),EINVAL,114);
    C(pthread_attr_setinheritsched(&a,PTHREAD_EXPLICIT_SCHED)==0 &&
      pthread_attr_getinheritsched(&a,&n)==0 && n==PTHREAD_EXPLICIT_SCHED,115);
    E(pthread_attr_setinheritsched(&a,2),EINVAL,116);
    C(pthread_attr_setschedpolicy(&a,0x54321)==0 &&
      pthread_attr_getschedpolicy(&a,&n)==0 && n==0x54321,117);
    struct sched_param sp={.sched_priority=-713};
    C(pthread_attr_setschedparam(&a,&sp)==0,118);
    memset(&sp,0x73,sizeof(sp));
    C(pthread_attr_getschedparam(&a,&sp)==0 && sp.sched_priority==-713,119);
    for(size_t i=4;i<sizeof(sp);i++) C(((unsigned char *)&sp)[i]==0x73,143);
    E(pthread_attr_setscope(&a,PTHREAD_SCOPE_PROCESS),ENOTSUP,120);
    E(pthread_attr_setscope(&a,-1),EINVAL,121);
    C(pthread_attr_getscope(&a,&n)==0 && n==PTHREAD_SCOPE_SYSTEM,122);
    E(pthread_attr_destroy(&a),0,123);
    struct { uint32_t before; pthread_mutexattr_t m; uint32_t after; } b={.before=0xabcdef01,.after=0xabcdef02};
    C(pthread_mutexattr_init(&b.m)==0,124);
    C(pthread_mutexattr_settype(&b.m,PTHREAD_MUTEX_ERRORCHECK)==0 &&
      pthread_mutexattr_setpshared(&b.m,1)==0,125);
    int robust=pthread_mutexattr_setrobust(&b.m,1);
    int pi=pthread_mutexattr_setprotocol(&b.m,PTHREAD_PRIO_INHERIT);
    if (robust!=0 && robust!=ENOSYS && robust!=EPERM) return 126;
    if (pi!=0 && pi!=ENOSYS && pi!=EPERM) return 127;
    uint32_t expected=0x82u|(!robust?4u:0u)|(!pi?8u:0u),bits=0;
    memcpy(&bits,&b.m,4);
    C(bits==expected && b.before==0xabcdef01 && b.after==0xabcdef02,128);
    C(pthread_mutexattr_setprotocol(&b.m,PTHREAD_PRIO_PROTECT)==ENOTSUP &&
      pthread_mutexattr_settype(&b.m,3)==EINVAL &&
      pthread_mutexattr_setrobust(&b.m,-1)==EINVAL &&
      pthread_mutexattr_setpshared(&b.m,-1)==EINVAL,129);
    C(pthread_mutexattr_getrobust(&b.m,&n)==0 && n==!robust,130);
    C(pthread_mutexattr_getprotocol(&b.m,&n)==0 && n==!pi,131);
    C(pthread_mutexattr_getpshared(&b.m,&n)==0 && n==1,132);
    C(pthread_mutexattr_gettype(&b.m,&n)==0 && n==2,133);
    C(pthread_mutexattr_setrobust(&b.m,0)==0 && pthread_mutexattr_setprotocol(&b.m,0)==0,134);
    C(pthread_mutexattr_destroy(&b.m)==0,135);
    memcpy(&bits,&b.m,4); C(bits==0x82,136);
    pthread_condattr_t ca;
    C(pthread_condattr_init(&ca)==0 && pthread_condattr_setpshared(&ca,1)==0,137);
    C(pthread_condattr_setclock(&ca,INT_MAX)==0 &&
      pthread_condattr_setclock(&ca,2)==EINVAL && pthread_condattr_setclock(&ca,3)==EINVAL &&
      pthread_condattr_setclock(&ca,-1)==EINVAL,138);
    clockid_t clk=0;
    C(pthread_condattr_getclock(&ca,&clk)==0 && clk==INT_MAX &&
      pthread_condattr_getpshared(&ca,&n)==0 && n==1,139);
    memcpy(&bits,&ca,4); C(bits==UINT32_MAX && pthread_condattr_destroy(&ca)==0,140);
    pthread_barrierattr_t ba;
    C(pthread_barrierattr_init(&ba)==0 && pthread_barrierattr_setpshared(&ba,1)==0 &&
      pthread_barrierattr_setpshared(&ba,-1)==EINVAL,141);
    memcpy(&bits,&ba,4); C(bits==0x80000000u && pthread_barrierattr_getpshared(&ba,&n)==0 &&
      n==1 && pthread_barrierattr_destroy(&ba)==0 && errno==177,142);
    return 42;
}
