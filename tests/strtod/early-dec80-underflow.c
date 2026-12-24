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
            for(unsigned i=0;i<104;i++) {
                unsigned cat=i%56,neg=((i%26)>=13),preset=(i/26)&1;
                uint16_t active=(uint16_t)(i<52?cw:cw&~1u);
                if(feclearexcept(FE_ALL_EXCEPT)) return 4;
                restore(active);
                if (i<104) {
                  static const char *const values[]={"1e-16573","1e-16574","1e-16575","1e-20000","10e-16575","0.01e-16573","0e-20000","0x1p-60000","1e-99999999999999999999","1e8222"};
                  if(neg) s[0]='-';
                  unsigned shape=i%13;
                  if(shape<10) strcpy(s+neg,values[shape]);
                  else if(shape==10) {
                    memset(s+neg,'1',321);
                    strcpy(s+neg+321,"e-17000");
                  } else if(shape==11) {
                    memset(s+neg,'0',4090);
                    strcpy(s+neg+4090,"1e-16575");
                  } else {
                    memset(s+neg,'0',4086);
                    strcpy(s+neg+4086,"1e-16575");
                  }
                } else {
                  static const char *const out[]={"4.69680383304892132002303071877232650657847432165379343569580544225230258804382146388724358710235388418077757582369745694E-4941","5.46779929782371190379260890042912972459857622354034501558147073054255753295009660521434106293874080779587102102080529665E-4951","2.73389964891185595189630445021456486229928811177017250779073536527127876647504830260717053146937040389793551051040264832E-4951","5.04315471466814025939401672598262890389711901726970686016324084471311404908609345056463905954758433429375286000323520984E-4932"};
                  if(neg) s[0]='-';
                  strcpy(s+neg,out[(i%40)-192]);
                }
                size_t n=strlen(s);
                for(size_t j=0;j<=n;j++) ws[j]=(unsigned char)s[j];
                char fmt[20];
                wchar_t wfmt[20];
                if(snprintf(fmt,sizeof(fmt),"%%%zuLf%%n",n)<0) return 3;
                for(unsigned j=0;j<sizeof(fmt)&&j<=strlen(fmt);j++) wfmt[j]=(unsigned char)fmt[j];
                for(unsigned op=0;op<4;op++) {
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
                    printf("%u:%u:%u:%u:%u:%u:%u:%d:%d:%02x:%02x:%02x:",loc,pc,rc,cat,i,op,neg,count,err,flags,sw&63u,mx&63u);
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
