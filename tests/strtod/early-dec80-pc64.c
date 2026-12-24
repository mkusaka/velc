#include <errno.h>
#include <fenv.h>
#include <locale.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <wchar.h>
#include "early-dec80-pc64-values.h"

static char s[12030];
static wchar_t ws[12030];
static const unsigned pcs[]={0,2,3,1};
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
        for(unsigned pi=0;pi<4;pi++) for(unsigned rc=0;rc<4;rc++) for(unsigned masks=0;masks<2;masks++) {
            if(fesetround(rcs[rc])) return 2;
            unsigned pc=pcs[pi];
            uint16_t cw=(uint16_t)((control()&~0x300u)|(pc<<8));
            for(unsigned i=0;i<4*VALUE_COUNT;i++) {
                const char *const *values=dec_values;
                unsigned cat=i%VALUE_COUNT,neg=(i/VALUE_COUNT)%2,preset=i/(2*VALUE_COUNT);
                // Retain direct threshold-side controls without repeatedly
                // exercising the unrelated huge non-shortcut decimal staging.
                if(cat<2 && (loc!=0 || pc!=3 || masks || preset)) continue;
                uint16_t active=(uint16_t)(cw&~masks);
                if(neg) s[0]='-';
                strcpy(s+neg,values[cat]);
                size_t n=strlen(s);
                strcat(s,"!6");
                for(size_t j=0;j<=n+2;j++) ws[j]=(unsigned char)s[j];
                char fmt[20];
                wchar_t wfmt[20];
                if(snprintf(fmt,sizeof(fmt),"%%%zuLf%%n",n)<0) return 3;
                for(unsigned j=0;j<sizeof(fmt)&&j<=strlen(fmt);j++) wfmt[j]=(unsigned char)fmt[j];
                for(unsigned op=0;op<(cat<2?2u:6u);op++) {
                    long double result=42;
                    int ok=1,count=-1;
                    if(op>=4) {
                      if(snprintf(fmt,sizeof(fmt),"%%%zuLf%%n",n-1)<0) return 3;
                      for(unsigned j=0;j<=strlen(fmt);j++) wfmt[j]=(unsigned char)fmt[j];
                    }
                    char *e;
                    wchar_t *we;
                    restore(active);
                    if(feclearexcept(FE_ALL_EXCEPT)) return 4;
                    if(preset) __asm__ volatile("fldz; fld1; fdiv %%st(1),%%st; fstp %%st(0); fstp %%st(0)":::"st","memory");
                    // Check independently whether flags reside in x87 or
                    // SSE; do not infer hardware effects from result bits.
                    uint16_t sw_before;
                    __asm__ volatile("fnstsw %0":"=a"(sw_before)::"memory");
                    uint32_t mx_before;
                    __asm__ volatile("stmxcsr %0":"=m"(mx_before)::"memory");
                    if(preset) { mx_before|=1u; __asm__ volatile("ldmxcsr %0"::"m"(mx_before):"memory"); }
                    errno=91;
                    switch(op) {
                    case 0: result=strtold(s,&e);count=(int)(e-s);break;
                    case 1: result=wcstold(ws,&we);count=(int)(we-ws);break;
                    case 2: case 4: ok=sscanf(s,fmt,&result,&count);break;
                    default: ok=swscanf(ws,wfmt,&result,&count);break;
                    }
                    int err=errno, flags=fetestexcept(FE_ALL_EXCEPT);
                    uint32_t mx;
                    uint16_t sw;
                    __asm__ volatile("stmxcsr %0":"=m"(mx)::"memory");
                    __asm__ volatile("fnstsw %0":"=a"(sw)::"memory");
                    if(((sw_before&63u)&~sw) || ((mx_before&63u)&~mx)
                       || ((mx^mx_before)&~0x3fu) || (preset&&!(flags&FE_DIVBYZERO))) fprintf(stderr,"control %u:%u:%u:%u:%u cw=%x expected=%x mx=%x before=%x sw=%x before=%x ex=%x\n",loc,pc,rc,i,op,control(),active,mx,mx_before,sw,sw_before,flags),exit(6);
                    unsigned char bits[10];
                    memcpy(bits,&result,10);
                    printf("%u:%u:%u:%u:%u:%u:%u:%d:%d:%d:%02x:%02x:%02x:%02x:%02x:%03x:%u:",loc,pc,rc,cat,i,op,neg,ok,count,err,flags,sw_before&63u,mx_before&63u,sw&63u,mx&63u,control(),masks);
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
