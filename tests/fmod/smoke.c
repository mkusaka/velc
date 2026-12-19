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
typedef double(*FnD)(double,double);
typedef float(*FnF)(float,float);
static const char *dn[]={"fmod"};
static const char *fn[]={"fmodf"};
#ifdef SHARED
static FnD d[1], dr[1];
static FnF f[1], fr[1];
#else
static FnD d[]={fmod};
static FnF f[]={fmodf};
#endif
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
static int case_(uint64_t x, uint32_t y, unsigned mode, unsigned sticky, unsigned old87, unsigned mask, uint64_t tb, uint32_t tf, int explicit) {
    D input={.u=x}; F in_f={.u=y};
    D target={.u=rng}; F target_f={.u=(uint32_t)(rng>>32)};
    if ((x ^ y) & 3) { target.u=x ^ rng; target_f.u=y ^ (uint32_t)(rng>>32); }
    if (x % 11 == 0) target.u=x;
    if (y % 7 == 0) target_f.u=y;
    if (x % 37 == 0) target.u &= UINT64_C(0x800fffffffffffff);
    if (y % 29 == 0) target_f.u &= 0x807fffff;
    if (explicit) { target.u=tb; target_f.u=tf; }
    unsigned start=0x1f80u|(mode<<13)|sticky|((sticky & 2) ? 0x8040u : 0);
    for (unsigned k=0;k<1;k++) {
        if (!(mask&(1u<<k))) continue;
        set_x87_status(old87); load_mxcsr(start);
        D obs={.f=d[k](input.f,target.f)};
        unsigned s=mxcsr(), s87=x87();
        set_x87_status(old87); load_mxcsr(start);
        F of={.f=f[k](in_f.f,target_f.f)};
        unsigned fs=mxcsr(), fs87=x87();
#ifdef SHARED
        set_x87_status(old87); load_mxcsr(start);
        D exp={.f=dr[k](input.f,target.f)};
        unsigned es=mxcsr(), es87=x87();
        set_x87_status(old87); load_mxcsr(start);
        F ef={.f=fr[k](in_f.f,target_f.f)};
        unsigned efs=mxcsr(), efs87=x87();
        if (obs.u!=exp.u || s!=es || s87!=es87) {
            fprintf(stderr,"%s x=%016llx mode=%u sticky=%u x87=%u got %016llx/%x/%u expected %016llx/%x/%u\n",dn[k],(unsigned long long)x,mode,sticky,old87,(unsigned long long)obs.u,s,s87,(unsigned long long)exp.u,es,es87); return 1;
        }
        if (of.u!=ef.u || fs!=efs || fs87!=efs87) {
            fprintf(stderr,"%s x=%08x mode=%u sticky=%u x87=%u got %08x/%x/%u expected %08x/%x/%u\n",fn[k],y,mode,sticky,old87,of.u,fs,fs87,ef.u,efs,efs87); return 1;
        }
#else
        (void)dn; (void)fn;
#endif
        digest=(digest^obs.u)*UINT64_C(1099511628211);
        digest=(digest^of.u)*UINT64_C(1099511628211);
        digest=(digest^(s|(s87<<16)))*UINT64_C(1099511628211);
        digest=(digest^(fs|(fs87<<16)))*UINT64_C(1099511628211);
        checks+=2;
    }
    return 0;
}
int main(int argc,char **argv) {
#ifdef SHARED
    if (argc<3) return 2;
    struct stat want, reference, got;
    if (stat(argv[1],&want)||stat(argv[2],&reference) ||
        (want.st_dev==reference.st_dev && want.st_ino==reference.st_ino)) return 3;
    void *h=dlopen(argv[1],RTLD_NOW|RTLD_LOCAL),*r=dlopen(argv[2],RTLD_NOW|RTLD_LOCAL);
    if (!h||!r) return 4;
    unsigned mask=argc>3?(unsigned)strtoul(argv[3],0,0):63u;
    for (unsigned i=0;i<1;i++) {
        if (!(mask&(1u<<i))) continue;
        Dl_info info;
#define LOAD(X,H,N,T,S) do { X=(T)dlsym(H,N); if (!X||!dladdr((void *)X,&info)|| \
    stat(info.dli_fname,&got)||got.st_dev!=S.st_dev||got.st_ino!=S.st_ino) return 5; } while(0)
        LOAD(d[i],h,dn[i],FnD,want); LOAD(f[i],h,fn[i],FnF,want);
        LOAD(dr[i],r,dn[i],FnD,reference); LOAD(fr[i],r,fn[i],FnF,reference);
#undef LOAD
    }
#else
    unsigned mask=argc>1?(unsigned)strtoul(argv[1],0,0):63u;
#endif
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
            for(unsigned j=0;j<sizeof dv/sizeof dv[0];++j)
                for (unsigned s=0;s<4;s++)
                  if (case_(dv[i]|((uint64_t)(s&1)<<63),fv[i]|((s&1)<<31),
                      m,flags[z],xflags[3-z],mask,dv[j]|((uint64_t)(s>>1)<<63),fv[j]|((s>>1)<<31),1)) return 1;
        for (unsigned i=0;i<5000;i++) {
            uint64_t a=next(); uint32_t b=(uint32_t)next();
            if (i&1) { a=(a&UINT64_C(0x800fffffffffffff))|((uint64_t)(990+i%100)<<52);
                       b=(b&0x807fffff)|((uint32_t)(111+i%40)<<23); }
            if (case_(a,b,m,flags[z],xflags[3-z],mask,0,0,0)) return 1;
        }
    }
    load_mxcsr(saved); set_x87_status(old);
    printf("fmoddiff %u calls digest %016llx\n",checks,(unsigned long long)digest);
    return 0;
}
