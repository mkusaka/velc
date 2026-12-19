#define _GNU_SOURCE 1
#include <math.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#ifdef SHARED
#include <dlfcn.h>
#include <sys/stat.h>
#endif

typedef union { double f; uint64_t u; } D;
typedef union { float f; uint32_t u; } F;

#define API(X) \
 X(fabs,double,(double)) X(fabsf,float,(float)) \
 X(copysign,double,(double,double)) X(copysignf,float,(float,float)) \
 X(finite,int,(double)) X(finitef,int,(float)) \
 X(__signbit,int,(double)) X(__signbitf,int,(float)) \
 X(__fpclassify,int,(double)) X(__fpclassifyf,int,(float))
#ifdef SHARED
#define DECL(S,R,A) static R(*p_##S) A;
#else
#define DECL(S,R,A) static R(*volatile p_##S) A = S;
#endif
API(DECL)

static unsigned mxcsr(void) {
    unsigned v;
    __asm__ volatile ("stmxcsr %0" : "=m"(v)::"memory");
    return v;
}
static void load_mxcsr(unsigned v) {
    __asm__ volatile ("ldmxcsr %0" : : "m"(v):"memory");
}
static unsigned x87(void) {
    unsigned short v;
    __asm__ volatile ("fnstsw %0" : "=m"(v)::"memory");
    return v & 63;
}
static int classify(uint64_t x, unsigned width) {
    unsigned p=width==32 ? 23 : 52, top=width==32 ? 255 : 2047;
    unsigned exp=(x>>p)&top;
    uint64_t frac=x&((UINT64_C(1)<<p)-1);
    if (!exp) return frac ? FP_SUBNORMAL : FP_ZERO;
    if (exp==top) return frac ? FP_NAN : FP_INFINITE;
    return FP_NORMAL;
}
static uint64_t rng=UINT64_C(0x1b6d82493780a5df);
static uint64_t random_bits(void) {
    rng ^= rng<<13; rng ^= rng>>7; rng ^= rng<<17; return rng;
}
static uint64_t digest=UINT64_C(1469598103934665603);
static unsigned checks;
#define MATCH(A,B) do { \
    uint64_t obs=(uint64_t)(A), ref=(uint64_t)(B); \
    if (obs!=ref || mxcsr()!=before || x87()!=old_x87) { \
        fprintf(stderr,"%s line %d x=%llx y=%llx got=%llx expected=%llx mx=%x before=%x x87=%x/%x\n", \
          #A,__LINE__,(unsigned long long)x,(unsigned long long)y,(unsigned long long)obs,(unsigned long long)ref,mxcsr(),before,x87(),old_x87); \
        return 1; \
    } \
    ++checks; digest=(digest^obs)*UINT64_C(1099511628211); \
} while (0)
static int exercise(uint64_t x, uint64_t y, uint32_t u, uint32_t v, unsigned before) {
    D a={.u=x}, b={.u=y};
    F c={.u=u}, d={.u=v};
    const unsigned old_x87=x87();
    load_mxcsr(before);
    uint64_t ds=UINT64_C(1)<<63;
    uint32_t fs=UINT32_C(1)<<31;
    MATCH(((D){.f=p_fabs(a.f)}).u,x&~ds);
    MATCH(((D){.f=p_copysign(a.f,b.f)}).u,(x&~ds)|(y&ds));
    MATCH(p___signbit(a.f),x>>63);
    MATCH(p_finite(a.f),((x>>52)&2047)!=2047);
    MATCH(p___fpclassify(a.f),classify(x,64));
    MATCH(((F){.f=p_fabsf(c.f)}).u,u&~fs);
    MATCH(((F){.f=p_copysignf(c.f,d.f)}).u,(u&~fs)|(v&fs));
    MATCH(p___signbitf(c.f),u>>31);
    MATCH(p_finitef(c.f),((u>>23)&255)!=255);
    MATCH(p___fpclassifyf(c.f),classify(u,32));
    return 0;
}
int main(int argc, char **argv) {
#ifdef SHARED
    if (argc!=2) return 2;
    struct stat want, got;
    if (stat(argv[1],&want)) return 2;
    void *h=dlopen(argv[1],RTLD_NOW|RTLD_LOCAL);
    if (!h) return 3;
#define LOAD(S,R,A) do { \
    Dl_info info; p_##S=(R(*) A)dlsym(h,#S); \
    if (!p_##S || !dladdr((void *)p_##S,&info) || stat(info.dli_fname,&got) || \
        got.st_dev!=want.st_dev || got.st_ino!=want.st_ino) return 4; \
} while(0);
    API(LOAD)
#else
    (void)argc; (void)argv;
#endif
    static const uint64_t ds[]={0,1,UINT64_C(0xfffffffffffff),UINT64_C(0x10000000000000),
      UINT64_C(0x3ff0000000000000), UINT64_C(0x7fefffffffffffff),
      UINT64_C(0x7ff0000000000000),UINT64_C(0x7ff0000000000001),UINT64_C(0x7ff7ffffffffffff),
      UINT64_C(0x7ff8000000000000),UINT64_C(0x7fffffffffffffff)};
    static const uint32_t fs[]={0,1,0x7fffff,0x800000,0x3f800000,0x7f7fffff,
      0x7f800000,0x7f800001,0x7fbfffff,0x7fc00000,0x7fffffff};
    unsigned original=mxcsr();
    const unsigned modes[]={0x1f80,0x3fa5,0x5f80,0x7fbf,0x9f80};
    for (unsigned m=0;m<sizeof modes/sizeof modes[0];++m) {
        for (unsigned i=0;i<sizeof ds/sizeof ds[0];++i)
            for (unsigned j=0;j<sizeof ds/sizeof ds[0];++j)
                for (unsigned signs=0;signs<4;++signs)
                    if (exercise(ds[i]|((uint64_t)(signs&1)<<63),
                                 ds[j]|((uint64_t)(signs>>1)<<63),
                                 fs[i]|((uint32_t)(signs&1)<<31),
                                 fs[j]|((uint32_t)(signs>>1)<<31),modes[m])) return 1;
        for (unsigned j=0;j<20000;++j) {
            uint64_t x=random_bits(), y=random_bits();
            uint32_t u=(uint32_t)random_bits(), v=(uint32_t)random_bits();
            if (exercise(x,y,u,v,modes[m])) return 1;
        }
    }
    load_mxcsr(original);
    printf("bitdiff %u calls digest %016llx\n",checks,(unsigned long long)digest);
    return 0;
}
