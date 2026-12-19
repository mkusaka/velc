#define _GNU_SOURCE
#include <errno.h>
#include <math.h>
#include <stdint.h>
#include <stdio.h>
#ifdef SHARED
#include <dlfcn.h>
#include <sys/stat.h>
#endif
typedef double(*Log)(double);
typedef union { double x; uint64_t bits; } D;
#ifdef SHARED
static Log impl, ref;
#else
static Log impl=log;
#endif
typedef struct {uint64_t value; unsigned mx,sw; int error;} Obs;
static uint64_t digest=1469598103934665603ULL,rng=0xd312c0aee001c7a3ULL;
static unsigned num;
static uint64_t random_(void){rng^=rng<<13;rng^=rng>>7;rng^=rng<<17;return rng;}
static Obs measure(Log f,D x,unsigned mx,unsigned sticky87){
    _Alignas(16) unsigned x87[7]={0x37f,sticky87,0xffff,0,0,0,0};
    __asm__ volatile("fldenv %0; ldmxcsr %1"::"m"(x87),"m"(mx):"memory");
    errno=123;
    D r={.x=f(x.x)};
    int e=errno;
    unsigned short sw;
    unsigned se;
    __asm__ volatile("fnstsw %0; stmxcsr %1":"=m"(sw),"=m"(se)::"memory");
    return (Obs){r.bits,se,sw,e};
}
static int check(uint64_t x,unsigned mode,unsigned pattern){
    static const unsigned flags[]={0,63,0x8040|2,0x8040|32};
    unsigned mx=0x1f80|(mode<<13)|flags[pattern];
    unsigned x87=(pattern*13)&63;
    Obs r=measure(impl,(D){.bits=x},mx,x87);
#ifdef SHARED
    Obs s=measure(ref,(D){.bits=x},mx,x87);
    if(r.value!=s.value||r.mx!=s.mx||r.sw!=s.sw||r.error!=s.error){
        fprintf(stderr,"input=%016llx mode=%u flags=%u: candidate %016llx/%x/%x/%d, reference %016llx/%x/%x/%d\n",
            (unsigned long long)x,mode,pattern,(unsigned long long)r.value,r.mx,r.sw,r.error,
            (unsigned long long)s.value,s.mx,s.sw,s.error);return 1;
    }
#endif
    digest=(digest^r.value)*1099511628211ULL;
    digest=(digest^r.mx^((uint64_t)r.sw<<32))*1099511628211ULL;
    digest=(digest^(unsigned)r.error)*1099511628211ULL;
    num++;
    return 0;
}
#ifdef SHARED
static Log owned(const char *path){
    void *h=dlopen(path,RTLD_NOW|RTLD_LOCAL);
    Log f=h?(Log)dlsym(h,"log"):0;Dl_info i;struct stat a,b;
    if(!f||!dladdr((void*)f,&i)||stat(path,&a)||stat(i.dli_fname,&b)||a.st_ino!=b.st_ino||a.st_dev!=b.st_dev)
        return 0;
    return f;
}
#endif
int main(int argc,char **argv){
#ifdef SHARED
    if(argc!=3||!(impl=owned(argv[1]))||!(ref=owned(argv[2])))return 2;
#else
    (void)argc;(void)argv;
#endif
    static const uint64_t borders[]={0,1,0x000fffffffffffffULL,0x0010000000000000ULL,
      0x3c90000000000000ULL,0x3ff0000000000000ULL,0x4080000000000000ULL,
      0x3fee000000000000ULL,0x3ff1090000000000ULL,0x3fe6000000000000ULL,
      0x40874910d52d3052ULL,0x4090000000000000ULL,0x7fefffffffffffffULL,
      0x7ff0000000000000ULL,0x7ff0000000000001ULL,0x7ff7ffffffffffffULL,
      0x7ff8000000000000ULL,0x7fffffffffffffffULL};
    for(unsigned m=0;m<4;m++) for(unsigned f=0;f<4;f++){
        for(unsigned j=0;j<128;j++)for(int d=-2;d<=2;d++){
            uint64_t u=0x3fe6000000000000ULL+((uint64_t)j<<45)+(uint64_t)d;
            if(check(u,m,f))return 1;
        }
        for(unsigned i=0;i<sizeof borders/sizeof borders[0];i++)
          for(int d=-16;d<=16;d++)
            for(unsigned s=0;s<2;s++){
                if(d<0&&borders[i]<(unsigned)-d)continue;
                uint64_t raw=borders[i]+(uint64_t)d;
                if(raw>>63)continue;
                if(check(raw|((uint64_t)s<<63),m,f))return 1;
            }
        for(unsigned i=0;i<15000;i++){
            uint64_t v=random_();
            if(i&1) v=(v&0x800fffffffffffffULL)|((uint64_t)(960+i%89)<<52);
            if(check(v,m,f))return 1;
        }
    }
    __asm__ volatile("fninit");
    unsigned mx=0x1f80;
    __asm__ volatile("ldmxcsr %0"::"m"(mx):"memory");
    printf("logdiff %u calls digest %016llx\n",num,(unsigned long long)digest);
}
