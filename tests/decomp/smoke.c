#define _GNU_SOURCE 1
#include <math.h>
#include <stdint.h>
#include <stdio.h>
#include <sys/mman.h>
#include <unistd.h>
#include <stdlib.h>
#ifdef SHARED
#include <dlfcn.h>
#include <sys/stat.h>
#endif
typedef union { double f; uint64_t u; } D;
typedef union { float f; uint32_t u; } F;
typedef double(*ND)(double,double);
typedef float(*NF)(float,float);
typedef double(*ED)(double,int*);
typedef float(*EF)(float,int*);
typedef double(*MD)(double,double*);
typedef float(*MF)(float,float*);
typedef struct { ND nd; NF nf; ED ed; EF ef; MD md; MF mf; } API;
#ifdef SHARED
static API candidate, reference;
#else
static API candidate={nextafter,nextafterf,frexp,frexpf,modf,modff};
#endif
static int *expo;
static double *integral_d;
static float *integral_f;
static unsigned mxcsr(void) {
    unsigned v;
    __asm__ volatile ("stmxcsr %0" : "=m"(v)::"memory"); return v;
}
static void load_mxcsr(unsigned v) {
    __asm__ volatile ("ldmxcsr %0" : : "m"(v):"memory");
}
static unsigned x87(void) {
    unsigned short v;
    __asm__ volatile ("fnstsw %0" : "=m"(v)::"memory"); return v&63;
}
static void set_x87_status(unsigned flags) {
    _Alignas(16) unsigned char env[28];
    __asm__ volatile ("fnstenv %0" : "=m"(env)::"memory");
    env[4]=(env[4]&192u)|flags;
    __asm__ volatile ("fldenv %0" :: "m"(env):"memory");
}
static uint64_t rng=UINT64_C(0xf01d4779b8a04ce1), digest=UINT64_C(1469598103934665603);
static unsigned checks;
static uint64_t next(void) {
    rng^=rng<<13; rng^=rng>>7; rng^=rng<<17; return rng;
}
typedef struct { uint64_t result, stored; unsigned sse, x87; } Observation;
static Observation measure(API *a, unsigned k, D x, F y, D dx, F dy,
                          unsigned start, unsigned old87){
    uint64_t returned=0,stored=0;
    *expo=0x62abcdef;
    if (k==4) *integral_d=1.125;
    if (k==5) *integral_f=1.125f;
    set_x87_status(old87); load_mxcsr(start);
    switch(k){
        case 0: returned=((D){.f=a->nd(x.f,dx.f)}).u; break;
        case 1: returned=((F){.f=a->nf(y.f,dy.f)}).u; break;
        case 2: returned=((D){.f=a->ed(x.f,expo)}).u; stored=(uint32_t)*expo; break;
        case 3: returned=((F){.f=a->ef(y.f,expo)}).u; stored=(uint32_t)*expo; break;
        case 4: returned=((D){.f=a->md(x.f,integral_d)}).u; stored=((D){.f=*integral_d}).u; break;
        case 5: returned=((F){.f=a->mf(y.f,integral_f)}).u; stored=((F){.f=*integral_f}).u; break;
    }
    return (Observation){returned,stored,mxcsr(),x87()};
}
static int case_(uint64_t x, uint32_t y, uint64_t dx, uint32_t dy,
                 unsigned mode, unsigned sticky, unsigned old87) {
    D input={.u=x}, target={.u=dx}; F in_f={.u=y}, tgt_f={.u=dy};
    unsigned start=0x1f80u|(mode<<13)|sticky;
    for (unsigned k=0;k<6;k++) {
        Observation a=measure(&candidate,k,input,in_f,target,tgt_f,start,old87);
#ifdef SHARED
        Observation r=measure(&reference,k,input,in_f,target,tgt_f,start,old87);
        if(a.result!=r.result || a.stored!=r.stored || a.sse!=r.sse || a.x87!=r.x87){
            fprintf(stderr,"API index %u mode %u SSE=%x x87=%x bits=%016llx,%08x -> %016llx,%08x got %016llx/%016llx/%x/%x expected %016llx/%016llx/%x/%x\n",
                k,mode,start,old87,(unsigned long long)x,y,(unsigned long long)dx,dy,
                (unsigned long long)a.result,(unsigned long long)a.stored,a.sse,a.x87,
                (unsigned long long)r.result,(unsigned long long)r.stored,r.sse,r.x87);
            return 1;
        }
#endif
        digest=(digest^a.result)*UINT64_C(1099511628211);
        digest=(digest^a.stored)*UINT64_C(1099511628211);
        digest=(digest^(a.sse|(a.x87<<16)))*UINT64_C(1099511628211);
        checks++;
    }
    return 0;
}
int main(int argc,char **argv) {
#ifdef SHARED
    if (argc!=3) return 2;
    struct stat want, ref, got;
    if (stat(argv[1],&want)||stat(argv[2],&ref) ||
        (want.st_dev==ref.st_dev && want.st_ino==ref.st_ino)) return 3;
    void *h=dlopen(argv[1],RTLD_NOW|RTLD_LOCAL),*r=dlopen(argv[2],RTLD_NOW|RTLD_LOCAL);
    if (!h||!r) return 4;
    struct { void **p, **q; const char *name; } syms[]={
      {(void**)&candidate.nd,(void**)&reference.nd,"nextafter"},
      {(void**)&candidate.nf,(void**)&reference.nf,"nextafterf"},
      {(void**)&candidate.ed,(void**)&reference.ed,"frexp"},
      {(void**)&candidate.ef,(void**)&reference.ef,"frexpf"},
      {(void**)&candidate.md,(void**)&reference.md,"modf"},
      {(void**)&candidate.mf,(void**)&reference.mf,"modff"}};
    for (unsigned i=0;i<6;i++){
        Dl_info info;
#define LOAD(X,H,N,S) do { *(X)=dlsym(H,N); if (!*(X)||!dladdr(*(X),&info)|| \
    stat(info.dli_fname,&got)||got.st_dev!=S.st_dev||got.st_ino!=S.st_ino) return 5; } while(0)
        LOAD(syms[i].p,h,syms[i].name,want);
        LOAD(syms[i].q,r,syms[i].name,ref);
#undef LOAD
    }
#else
    (void)argc; (void)argv;
#endif
    long pagesize=sysconf(_SC_PAGESIZE);
    if (pagesize<4096) return 6;
    unsigned char *p=mmap(0,2*(size_t)pagesize,PROT_READ|PROT_WRITE,
                          MAP_PRIVATE|MAP_ANONYMOUS,-1,0);
    if (p==MAP_FAILED||mprotect(p+pagesize,(size_t)pagesize,PROT_NONE)) return 7;
    expo=(int *)(p+pagesize-sizeof(*expo));
    integral_d=(double *)(p+pagesize-sizeof(*integral_d));
    integral_f=(float *)(p+pagesize-sizeof(*integral_f));
    unsigned saved=mxcsr(), old=x87();
    static const uint64_t dv[]={0,1,UINT64_C(0xfffffffffffff),UINT64_C(0x10000000000000),
      UINT64_C(0x3fdfffffffffffff),UINT64_C(0x3fe0000000000000),UINT64_C(0x3fe0000000000001),
      UINT64_C(0x3fefffffffffffff),UINT64_C(0x3ff0000000000000),UINT64_C(0x3ff0000000000001),
      UINT64_C(0x3ff7ffffffffffff),UINT64_C(0x3ff8000000000000),UINT64_C(0x3ff8000000000001),
      UINT64_C(0x3fffffffffffffff),UINT64_C(0x4000000000000000),UINT64_C(0x4000000000000001),
      UINT64_C(0x432fffffffffffff),UINT64_C(0x4330000000000000),UINT64_C(0x4330000000000001),
      UINT64_C(0x7fefffffffffffff),UINT64_C(0x7ff0000000000000),UINT64_C(0x7ff0000000000001),
      UINT64_C(0x7ff7ffffffffffff),UINT64_C(0x7ff8000000000000),UINT64_C(0x7fffffffffffffff)};
    static const uint32_t fv[]={0,1,0x7fffff,0x800000,
      0x3effffff,0x3f000000,0x3f000001,0x3f7fffff,0x3f800000,0x3f800001,
      0x3fbfffff,0x3fc00000,0x3fc00001,0x3fffffff,0x40000000,0x40000001,
      0x4affffff,0x4b000000,0x4b000001,0x7f7fffff,0x7f800000,0x7f800001,
      0x7fbfffff,0x7fc00000,0x7fffffff};
    static const unsigned flags[]={0,3,32,63}, xflags[]={0,5,32,63};
    for (unsigned m=0;m<4;m++) for (unsigned z=0;z<4;z++) {
        for (unsigned i=0;i<sizeof dv/sizeof dv[0];++i)
            for (unsigned j=0;j<sizeof dv/sizeof dv[0];++j)
                for (unsigned s=0;s<4;s++)
                    if (case_(dv[i]|((uint64_t)(s&1)<<63),fv[i]|((s&1)<<31),
                        dv[j]|((uint64_t)(s>>1)<<63),fv[j]|((s>>1)<<31),
                        m,flags[z],xflags[3-z])) return 1;
        for (unsigned i=0;i<10000;i++) {
            uint64_t a=next(), c=next(); uint32_t b=(uint32_t)next(), d=(uint32_t)next();
            if (i&1) { a=(a&UINT64_C(0x800fffffffffffff))|((uint64_t)(990+i%100)<<52);
                       b=(b&0x807fffff)|((uint32_t)(111+i%40)<<23); }
            if (i%11==0) { a &= UINT64_C(0x800fffffffffffff); b &= 0x807fffff; }
            if (case_(a,b,c,d,m,flags[z],xflags[3-z])) return 1;
        }
    }
    load_mxcsr(saved); set_x87_status(old);
    printf("decompdiff %u calls digest %016llx\n",checks,(unsigned long long)digest);
    return 0;
}
