#define main previous_pattr_smoke
#include "../pattr/smoke.c"
#undef main
#include <stddef.h>
#include <stdio.h>

struct image {
    size_t stack,guard,top;
    int detach,inherit,policy,priority;
    int reserved[4];
};
_Static_assert(sizeof(struct image)==sizeof(pthread_attr_t),"image");
static int same_attr(const pthread_attr_t *a,const struct image *m)
{
    return !memcmp(a,m,sizeof *m) && errno==177;
}
#define X(expr) do{if(!(expr)){fprintf(stderr,"pattr lens line %d errno %d\n",__LINE__,errno);return 1;}}while(0)

static int typed(void) {
    struct {uint64_t left;pthread_attr_t a;uint64_t right;} b;
    struct image m={0};
    pthread_attr_t *a=&b.a;
    size_t sz=0,g=0;
    int n;
    const int ints[]={INT_MIN,-713,-1,0,1,2,INT_MAX};
    const size_t guards[]={0,4096,SIZE_MAX/8-1,SIZE_MAX/8,SIZE_MAX/8+1,SIZE_MAX};
    char area[8192] __attribute__((aligned(32)));
    struct sched_param sp;
    memset(&b,0xa5,sizeof b);
    errno=177;
    X(!pthread_attr_init(a) && !pthread_attr_getstacksize(a,&sz) &&
        !pthread_attr_getguardsize(a,&g) && sz==262144 && g==8192);
    m.stack=sz; m.guard=g;
    X(same_attr(a,&m));
    /* musl LP64 opaque-object diagnostic. These bytes are never passed to
       pthread_create or to another libc and are never interpreted as a live synchronization object. */
    for(unsigned i=0;i<4;i++)m.reserved[i]=(int)(0x51520102u+i);
    memcpy(a,&m,sizeof m);
    for(unsigned i=0;i<sizeof ints/sizeof *ints;i++){
        const int value=ints[i], accepted=value==0||value==1;
        X(pthread_attr_setdetachstate(a,value)==(accepted?0:EINVAL));
        if(accepted)m.detach=value;
        X(same_attr(a,&m) && !pthread_attr_getdetachstate(a,&n) && n==m.detach);
        X(pthread_attr_setinheritsched(a,value)==(accepted?0:EINVAL));
        if(accepted)m.inherit=value;
        X(same_attr(a,&m) && !pthread_attr_getinheritsched(a,&n) && n==m.inherit);
        X(!pthread_attr_setschedpolicy(a,value));
        m.policy=value;
        X(same_attr(a,&m) && !pthread_attr_getschedpolicy(a,&n) && n==m.policy);
        memset(&sp,0xc7,sizeof sp);
        sp.sched_priority=value;
        X(!pthread_attr_setschedparam(a,&sp));
        m.priority=value;
        sp.sched_priority=13;
        X(same_attr(a,&m) && !pthread_attr_getschedparam(a,&sp) && sp.sched_priority==m.priority);
        for(size_t j=sizeof(int);j<sizeof sp;j++)X(((unsigned char *)&sp)[j]==0xc7);
    }
    for(unsigned i=0;i<sizeof guards/sizeof *guards;i++){
        const size_t v=guards[i];
        X(pthread_attr_setguardsize(a,v)==(v<=SIZE_MAX/8?0:EINVAL));
        if(v<=SIZE_MAX/8)m.guard=v;
        X(same_attr(a,&m) && !pthread_attr_getguardsize(a,&g) && g==m.guard);
    }
    const size_t stacks[]={0,2047,2048,4095,4096,sizeof area,2048+SIZE_MAX/4,2048+SIZE_MAX/4+1,SIZE_MAX};
    for(unsigned i=0;i<sizeof stacks/sizeof *stacks;i++){
        const size_t v=stacks[i];
        const int ok=v>=2048 && v<=2048+SIZE_MAX/4;
        X(pthread_attr_setstacksize(a,v)==(ok?0:EINVAL));
        if(ok){m.stack=v;m.top=0;}
        X(same_attr(a,&m) && !pthread_attr_getstacksize(a,&sz) && sz==m.stack);
    }
    X(!pthread_attr_setstack(a,area,sizeof area));
    m.stack=sizeof area; m.top=(uintptr_t)area+sizeof area;
    void *base=NULL;
    X(same_attr(a,&m) && !pthread_attr_getstack(a,&base,&sz) && sz==sizeof area && base==area);
    X(pthread_attr_setstack(a,area,2047)==EINVAL && same_attr(a,&m));
    X(!pthread_attr_setstacksize(a,2048));
    m.stack=2048;m.top=0;
    X(pthread_attr_getstack(a,&base,&sz)==EINVAL && base==area && sz==sizeof area && same_attr(a,&m));
    X(!pthread_attr_destroy(a) && same_attr(a,&m) && b.left==0xa5a5a5a5a5a5a5a5ULL && b.right==b.left);
    return 0;
}
static uint32_t image32(const void *p) {uint32_t u;memcpy(&u,p,4);return u;}
static int packed(void)
{
    pthread_mutexattr_t m;
    pthread_condattr_t c;
    pthread_barrierattr_t b;
    int n;
    clockid_t clk;
    X(!pthread_mutexattr_init(&m) && !pthread_condattr_init(&c) &&
        !pthread_barrierattr_init(&b) && !image32(&m)&&!image32(&c)&&!image32(&b));
    uint32_t seed=0x87de3510u;
    for(unsigned i=0;i<257;i++){
        seed=seed*1664525u+1013904223u;
        /* Platform ABI diagnostic: preserve opaque non-target bits. */
        uint32_t old=seed, expected=old;
        memcpy(&m,&old,4);
        int v=(int)(i%3);
        X(!pthread_mutexattr_settype(&m,v));
        expected=(expected&~3u)|(unsigned)v;
        X(image32(&m)==expected && !pthread_mutexattr_gettype(&m,&n) && n==v);
        X(pthread_mutexattr_settype(&m,-1)==EINVAL && image32(&m)==expected);
        v=(int)(i&1);
        X(!pthread_mutexattr_setpshared(&m,v));
        expected=(expected&~128u)|((unsigned)v<<7);
        X(image32(&m)==expected && !pthread_mutexattr_getpshared(&m,&n) && n==v);
        X(!pthread_mutexattr_setrobust(&m,0));
        expected&=~4u;
        X(image32(&m)==expected && !pthread_mutexattr_getrobust(&m,&n) && n==0);
        X(!pthread_mutexattr_setprotocol(&m,0));
        expected&=~8u;
        X(image32(&m)==expected && !pthread_mutexattr_getprotocol(&m,&n) && n==0);
        X(pthread_mutexattr_setprotocol(&m,2)==ENOTSUP && image32(&m)==expected);
        memcpy(&c,&old,4);
        const int time=(i&1)?INT_MAX:1;
        X(!pthread_condattr_setclock(&c,time));
        expected=(old&0x80000000u)|(unsigned)time;
        X(image32(&c)==expected && !pthread_condattr_getclock(&c,&clk) && clk==time);
        X(pthread_condattr_setclock(&c,2)==EINVAL && image32(&c)==expected);
        X(!pthread_condattr_setpshared(&c,v));
        expected=(expected&0x7fffffffu)|((unsigned)v<<31);
        X(image32(&c)==expected && !pthread_condattr_getpshared(&c,&n) && n==v);
        memcpy(&b,&old,4);
        X(!pthread_barrierattr_setpshared(&b,v));
        expected=(unsigned)v<<31;
        X(image32(&b)==expected && !pthread_barrierattr_getpshared(&b,&n) && n==v);
        X(pthread_barrierattr_setpshared(&b,2)==EINVAL && image32(&b)==expected);
    }
    X(!pthread_mutexattr_destroy(&m) && !pthread_condattr_destroy(&c) && !pthread_barrierattr_destroy(&b));
    return 0;
}
int main(int argc,char **argv)
{
    int r=previous_pattr_smoke(argc,argv);
    if(r!=42){fprintf(stderr,"prior attr fixture exit %d\n",r);return 1;}
    X(!typed() && !packed() && errno==177);
    puts("pthread attribute full image, actual lens preservation, and legacy fixture passed");
    return 103;
}
