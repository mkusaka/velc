#include <errno.h>
#include <fenv.h>
#include <locale.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <wchar.h>

static char s[12030];
static wchar_t ws[12030];
#include "s65-values.h"
static const unsigned pcs[]={0,2,3};
static const int rcs[]={FE_TONEAREST,FE_UPWARD,FE_DOWNWARD,FE_TOWARDZERO};
static const char *const locales[]={"C","C.UTF-8"};
static uint16_t control(void) {
    uint16_t c;
    __asm__ volatile("fnstcw %0":"=m"(c)::"memory");
    return c;
}
static void restore(uint16_t c) {
    __asm__ volatile("fldcw %0"::"m"(c):"memory");
}
int main(void) {
    uint16_t saved=control();
    unsigned rows=0;
    for(unsigned loc=0;loc<2;loc++) {
        if(!setlocale(LC_ALL,locales[loc])) return 1;
        for(unsigned pi=0;pi<3;pi++) for(unsigned rc=0;rc<4;rc++) {
            if(fesetround(rcs[rc])) return 2;
            unsigned pc=pcs[pi];
            uint16_t cw=(uint16_t)((control()&~0x300u)|(pc<<8));
            for(unsigned i=0;i<64;i++) {
                unsigned sample=i%16, neg=(i&16u)!=0, preset=(i/8)&1;
                uint16_t active=(uint16_t)(i<32?cw:cw&~1u);
                if(feclearexcept(FE_ALL_EXCEPT)) return 4;
                restore(active);
                if(neg) s[0]='-';
                strcpy(s+neg, sample<12 ? values[sample] : excluded[sample-12]);
                size_t n=strlen(s);
                for(size_t j=0;j<=n;j++) ws[j]=(unsigned char)s[j];
                char fmt[20];
                wchar_t wfmt[20];
                if(snprintf(fmt,sizeof(fmt),"%%%zuLf%%n",n)<0) return 3;
                for(unsigned j=0;j<sizeof(fmt)&&j<=strlen(fmt);j++) wfmt[j]=(unsigned char)fmt[j];
                for(unsigned op=0;op<(sample<12&&sample%3==1?1u:4u);op++) {
                    long double result;
                    int ok=1,count=-1;
                    char *e;
                    wchar_t *we;
                    if(feclearexcept(FE_ALL_EXCEPT)) return 4;
                    if(preset && feraiseexcept(FE_DIVBYZERO)) return 5;
                    // Check independently whether flags reside in x87 or
                    // SSE; do not infer hardware effects from result bits.
                    uint32_t mx_before;
                    __asm__ volatile("stmxcsr %0":"=m"(mx_before)::"memory");
                    errno=91;
                    switch(op) {
                    case 0: result=strtold(s,&e);count=(int)(e-s);break;
                    case 1: result=wcstold(ws,&we);count=(int)(we-ws);break;
                    case 2: ok=sscanf(s,fmt,&result,&count);break;
                    default: ok=swscanf(ws,wfmt,&result,&count);break;
                    }
                    int err=errno, flags=fetestexcept(FE_ALL_EXCEPT);
                    uint32_t mx;
                    uint16_t sw;
                    __asm__ volatile("stmxcsr %0":"=m"(mx)::"memory");
                    __asm__ volatile("fnstsw %0":"=a"(sw)::"memory");
                    if(ok!=1 || count!=(int)n || control()!=active
                       || ((mx^mx_before)&~0x3fu) || (preset&&!(flags&FE_DIVBYZERO))) return 6;
                    unsigned char bits[10];
                    memcpy(bits,&result,10);
                    printf("%u:%u:%u:%u:%u:%u:%u:%d:%d:%02x:%02x:%02x:",loc,pc,rc,sample,i,op,neg,count,err,flags,sw&63u,mx&63u);
                    for(unsigned j=0;j<10;j++) printf("%02x",bits[j]);
                    puts("");
                    rows++;
                }
                restore(cw);
            }
        }
    }
    restore(saved);
    printf("rows=%u\n",rows);
    return 0;
}
