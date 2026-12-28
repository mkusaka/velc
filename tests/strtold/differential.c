#define _GNU_SOURCE
#include <errno.h>
#include <fenv.h>
#include <locale.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <unistd.h>
#include <float.h>
#include "../strtod/hex-once.h"
_Static_assert(LDBL_MANT_DIG==64 && LDBL_MAX_EXP==16384 && sizeof(long double)==16,"binary80 x86_64 system V required");
struct Result { uint32_t id;uint8_t mode,which; uint16_t se; uint64_t mant;int32_t used,err,flags,reserved; };
_Static_assert(sizeof(struct Result)==32,"wire size");
static locale_t utf;
static long double in_utf(const char *s,char **end) { return strtold_l(s,end,utf); }
HEX_ONCE_ONE(long double, in_utf, LDBL_MANT_DIG, LDBL_MIN_EXP - LDBL_MANT_DIG)
static int emit(const char *s,uint32_t id) {
    static const int modes[]={FE_TONEAREST,FE_DOWNWARD,FE_UPWARD,FE_TOWARDZERO};
    struct Result r[8];
    for(unsigned a=0;a<4;a++) for(unsigned call=0;call<2;call++){
        if(fesetround(modes[a]) || feclearexcept(FE_ALL_EXCEPT)) return 2;
        errno=91;
        char *end=0;
        long double val=call ? once_in_utf(s,&end) : strtold(s,&end);
        uint64_t mant;
        uint16_t se;
        memcpy(&mant,&val,8);
        memcpy(&se,(unsigned char *)&val+8,2);
        int used=end?(int)(end-s):-1, e=errno, flags=fetestexcept(FE_ALL_EXCEPT);
        r[a*2+call]=(struct Result){id,(uint8_t)a,(uint8_t)call,se,mant,used,e,flags,0};
    }
    return write(1,r,sizeof(r))!=(ssize_t)sizeof(r)?3:0;
}
int main(void){
    enum { SIZE=32768 };
    void *p=mmap(0,SIZE+4096,PROT_READ|PROT_WRITE,MAP_PRIVATE|MAP_ANONYMOUS,-1,0);
    if(p==MAP_FAILED || mprotect((char *)p+SIZE,4096,PROT_NONE)) return 4;
    char *edge=(char *)p+SIZE;
    utf=newlocale(LC_ALL_MASK,"C.UTF-8",(locale_t)0);
    if(!utf || !setlocale(LC_ALL,"C")) return 5;
    char b[4096],line[SIZE]; size_t total=0;
    uint32_t id=0;
    ssize_t got;
    while((got=read(0,b,sizeof b))>0) for(ssize_t j=0;j<got;j++){
        if(b[j]!='\n'){
            if(total>=SIZE-1) return 6;
            line[total++]=b[j]; continue;
        }
        char *s=edge-total-1;
        memcpy(s,line,total);edge[-1]=0;
        int r=emit(s,id++);if(r)return r;
        total=0;
    }
    if(got<0||total) return 7;
    freelocale(utf);
    return id>100?0:8;
}
