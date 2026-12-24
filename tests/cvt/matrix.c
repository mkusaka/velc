#define _GNU_SOURCE
#include <errno.h>
#include <fenv.h>
#include <limits.h>
#include <locale.h>
#include <pthread.h>
#include <sys/mman.h>
#include <unistd.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
static unsigned rows;
static void require(int ok){if(!ok){fprintf(stderr,"cvt row %u failed\n",rows);exit(71);}}
static double from_bits(uint64_t i){double x;memcpy(&x,&i,sizeof x);return x;}
static void reset_env(void){require(!feclearexcept(FE_ALL_EXCEPT));errno=79;}
#ifndef CANDIDATE_EXTRA
static int nfinite(uint64_t i){return ((i>>52)&2047)==2047;}
static int allowed_f(double x,int n){
    char b[1720];
    int p=n<0 || n>1400?1400:n;
    int l=snprintf(b,sizeof b,"%.*f",p,x);
    require(l>0 && l<(int)sizeof b);
    if(l>=1500)return 0; /* Pinned writes to tmp[1500] via sprintf. */
    size_t i=b[0]=='-';
    if(b[i]=='0' && i+2>(size_t)l)return 0; /* No initialized text at the pinned scan start. */
    int zeros=b[i]=='0'?(int)strspn(b+i+2,"0"):-(int)strcspn(b+i,".");
    return p<=zeros || p-zeros!=16; /* Avoid pinned ecvt's digit-16 NUL write. */
}
static void emit(char api,uint64_t b,int n,const char *s,int dp,int neg,int e,int flags){
    require(s!=NULL);
    printf("%c %016llx %d %d %d %d %02x %s\n",api,(unsigned long long)b,n,dp,neg,e,flags,s);
    ++rows;
}
#endif
#ifdef CANDIDATE_EXTRA
static void *bounded_extra(void *unused){
    (void)unused;
    int dp=321,sign=432;
    reset_env();require(!ecvt(from_bits(UINT64_C(0x7ff8000000000000)),5,&dp,&sign)
        && errno==EINVAL && dp==321 && sign==432 && !fetestexcept(FE_ALL_EXCEPT));
    reset_env();require(!fcvt(from_bits(UINT64_C(0xfff0000000000000)),5,&dp,&sign)
        && errno==EINVAL && dp==321 && sign==432 && !fetestexcept(FE_ALL_EXCEPT));
    char *r=ecvt(1.0,16,&dp,&sign);require(r && strcmp(r,"1000000000000000")==0 && dp==1 && sign==0);
    r=fcvt(0.0,0,&dp,&sign);require(r && strcmp(r,"0")==0 && dp==1 && sign==0);
    r=fcvt(from_bits(UINT64_C(0x7fefffffffffffff)),1400,&dp,&sign);require(r && strlen(r)==15 && dp==309 && sign==0);
    char a[1720],b[1720];require(gcvt(from_bits(1),INT_MAX,a)==a && gcvt(from_bits(1),1400,b)==b && !strcmp(a,b));
    return NULL;
}
int main(void){
    const long page=sysconf(_SC_PAGESIZE);
    require(page==4096);
    char *m=mmap(NULL,page*2+16384,PROT_NONE,MAP_PRIVATE|MAP_ANONYMOUS,-1,0);
    require(m!=MAP_FAILED && !mprotect(m+page,16384,PROT_READ|PROT_WRITE));
    pthread_attr_t a; pthread_t t;
    require(!pthread_attr_init(&a));
    require(!pthread_attr_setstack(&a,m+page,16384));
    require(!pthread_create(&t,&a,bounded_extra,NULL));
    require(!pthread_join(t,NULL) && !pthread_attr_destroy(&a));
    require(!munmap(m,page*2+16384));
    puts("strict candidate-only bounded legacy routes on 16KiB guarded stack");
    return 0;
}
#else
int main(void){
    const uint64_t samples[]={UINT64_C(0),UINT64_C(0x8000000000000000),UINT64_C(1),
        UINT64_C(0x8000000000000001),UINT64_C(0x000fffffffffffff),UINT64_C(0x0010000000000000),
        UINT64_C(0x3d10000000000000),UINT64_C(0x3fb999999999999a),UINT64_C(0x3fdfffffffffffff),
        UINT64_C(0x3fe0000000000000),UINT64_C(0x3ff0000000000000),UINT64_C(0xbff0000000000000),
        UINT64_C(0x4023ffffffffffff),UINT64_C(0x4340000000000000),UINT64_C(0x7fefffffffffffff),
        UINT64_C(0xffefffffffffffff),UINT64_C(0x7ff0000000000000),UINT64_C(0xfff0000000000000),
        UINT64_C(0x7ff8000000000001),UINT64_C(0xfff8000000000001)};
    const int modes[]={FE_TONEAREST,FE_UPWARD,FE_DOWNWARD,FE_TOWARDZERO};
    const int ns[]={INT_MIN,-17,-1,0,1,2,3,6,14,15,16,17,24,63,300,767,1074,1399,1400,1401,2048};
    for(unsigned mode=0;mode<4;mode++){
        require(!fesetround(modes[mode]));
        require(setlocale(LC_ALL,(mode&1)?"C.UTF-8":"C")!=NULL);
        uint64_t state=UINT64_C(0x32648a09ce1a27b0);
        for(unsigned i=0;i<148;i++){
            state=state*UINT64_C(6364136223846793005)+1;
            uint64_t bits=i<sizeof samples/sizeof *samples?samples[i]:state;
            double x=from_bits(bits);
            for(unsigned j=0; j<sizeof ns/sizeof *ns; j++){
                int n=ns[j],dp=100,neg=101;
                char out[1722];memset(out,0xcc,sizeof out);
                reset_env();
                require(gcvt(x,n,out+1)==out+1);
                int e=errno,flags=fetestexcept(FE_ALL_EXCEPT);
                require((unsigned char)out[0]==0xcc && (unsigned char)out[1721]==0xcc && strlen(out+1)<1720);
                emit('g',bits,n,out+1,0,0,e,flags);
                if(nfinite(bits))continue;
                if(n!=16){
                    reset_env();char *s=ecvt(x,n,&dp,&neg);
                    e=errno;flags=fetestexcept(FE_ALL_EXCEPT);emit('e',bits,n,s,dp,neg,e,flags);
                }
                if(allowed_f(x,n)){
                    reset_env();char *s=fcvt(x,n,&dp,&neg);
                    e=errno;flags=fetestexcept(FE_ALL_EXCEPT);emit('f',bits,n,s,dp,neg,e,flags);
                }else {printf("skip-defined-f %016llx %d\n",(unsigned long long)bits,n);}
            }
        }
    }
    int dp,sign;
    char *a=ecvt(1.25,4,&dp,&sign);
    char *b=fcvt(1.25,2,&dp,&sign);
    require(a && a==b && dp==1 && sign==0);
    printf("rows=%u\n",rows);
    return 0;
}
#endif
