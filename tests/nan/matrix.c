#define _GNU_SOURCE
#include <errno.h>
#include <fenv.h>
#include <float.h>
#include <math.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <unistd.h>
_Static_assert(FLT_MANT_DIG==24 && DBL_MANT_DIG==53 && LDBL_MANT_DIG==64 && sizeof(long double)==16,"SysV binary80");
static unsigned rows;
static void check(int ok){if(!ok){fprintf(stderr,"NaN row %u failed\n",rows);exit(77);}}
int main(void){
    const int mode[]={FE_TONEAREST,FE_TOWARDZERO,FE_UPWARD,FE_DOWNWARD};
    const int flags[]={0,FE_INEXACT,FE_DIVBYZERO,FE_INVALID|FE_UNDERFLOW,FE_ALL_EXCEPT};
    const long page=sysconf(_SC_PAGESIZE);check(page>=4096);
    char *map=mmap(NULL,page*2,PROT_NONE,MAP_PRIVATE|MAP_ANONYMOUS,-1,0);
    check(map!=MAP_FAILED && mprotect(map,page,PROT_READ|PROT_WRITE)==0);
    char *empty=map+page-1;*empty=0;
    char big[4096];memset(big,'9',sizeof big-1);big[sizeof big-1]=0;
    const char *tags[]={empty,"","0","1","18446744073709551615","0x123","0x80000000000",
        "SNaN","mixedCase_name_4","-42","format text",big};
    double (*volatile n64)(const char *)=nan;
    float (*volatile n32)(const char *)=nanf;
    long double (*volatile n80)(const char *)=nanl;
    for(unsigned m=0;m<sizeof mode/sizeof *mode;m++){
        check(!fesetround(mode[m]));
        for(unsigned k=0;k<sizeof flags/sizeof *flags;k++){
            for(unsigned j=0;j<sizeof tags/sizeof *tags;j++){
                check(!feclearexcept(FE_ALL_EXCEPT));if(flags[k])check(!feraiseexcept(flags[k]));
                const int before=fetestexcept(FE_ALL_EXCEPT);
                errno=71;
                float x=n32(tags[j]);uint32_t xbits;memcpy(&xbits,&x,sizeof xbits);
                check(errno==71 && fetestexcept(FE_ALL_EXCEPT)==before && fegetround()==mode[m]);
                double y=n64(tags[j]);uint64_t ybits;memcpy(&ybits,&y,sizeof ybits);
                check(errno==71 && fetestexcept(FE_ALL_EXCEPT)==before && fegetround()==mode[m]);
                long double z=n80(tags[j]);uint64_t zsig;uint16_t zse;
                memcpy(&zsig,&z,sizeof zsig);memcpy(&zse,(const char *)&z+8,sizeof zse);
                check(errno==71 && fetestexcept(FE_ALL_EXCEPT)==before && fegetround()==mode[m]);
                check(xbits==UINT32_C(0x7fc00000) && ybits==UINT64_C(0x7ff8000000000000)
                     && zsig==UINT64_C(0xc000000000000000) && zse==0x7fff);
                printf("%08x %016llx %016llx %04x %02x\n",xbits,(unsigned long long)ybits,
                        (unsigned long long)zsig,(unsigned)zse,(unsigned)before);
                ++rows;
            }
        }
    }
    check(rows==240 && !munmap(map,page*2));
    return 0;
}
