#include <errno.h>
#include <fenv.h>
#include <locale.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <wchar.h>

static char s[4120];
static wchar_t ws[4120];
static const unsigned pcs[]={0,2,3};
static const int rcs[]={FE_TONEAREST,FE_UPWARD,FE_DOWNWARD,FE_TOWARDZERO};
static const char *const locales[]={"C","C.UTF-8"};
static uint32_t random_state;
static uint32_t next(void) {
    random_state^=random_state<<13;random_state^=random_state>>17;random_state^=random_state<<5;
    return random_state;
}
static uint16_t control(void) {
    uint16_t c;
    __asm__ volatile("fnstcw %0":"=m"(c)::"memory");
    return c;
}
static void restore(uint16_t c) {
    __asm__ volatile("fldcw %0"::"m"(c):"memory");
}
static void generate(unsigned type,unsigned neg) {
    char *p=s;
    if(neg) *p++='-';
    switch(type) {
    case 0: strcpy(p,"1.68e-4932"); return;
    case 1: {
        static const char *const edge[]={"8.4e-4933","4.2e-4933","2.1e-4933","9e-4933"};
        strcpy(p,edge[next()%4]); return;
    }
    case 2:
    case 9: {
        static const char *const lead[]={"1.3","6.1","3.1","1.6"};
        unsigned band=next()%4;
        unsigned n=type==9 ? 321 : 15+next()%306;
        memcpy(p,lead[band],3);
        p+=3;n-=2;
        while(n--) *p++=(char)('0'+next()%10);
        strcpy(p,band?"e-4933":"e-4932"); return;
    }
    case 3:
    case 10: {
        unsigned target=type==3 ? 4096:4097;
        while((unsigned)(p-s)<target-9) *p++='0';
        strcpy(p,"2.1e-4933"); return;
    }
    case 4: strcpy(p,"0.00012e-4929"); return;
    case 5: strcpy(p,"3.362103143112093506262677817321752602e-4932"); return;
    case 6: strcpy(p,"3.362103143112093506262677817321752603e-4932"); return;
    case 7: strcpy(p,"1.05e-4933"); return;
    case 8: strcpy(p,"0x1.fffffp-16385"); return;
    case 11: strcpy(p,"1e-4952"); return;
    case 12: strcpy(p,"1e8222"); return;
    case 13: strcpy(p,"8e-4932"); return;
    }
    abort();
}
int main(int argc,char **argv) {
    uint32_t seed=argc>1?(uint32_t)strtoul(argv[1],NULL,10):0xd7f6d977u;
    uint16_t saved=control();
    unsigned rows=0;
    for(unsigned loc=0;loc<2;loc++) {
        if(!setlocale(LC_ALL,locales[loc])) return 1;
        for(unsigned pi=0;pi<3;pi++) for(unsigned rc=0;rc<4;rc++) {
            if(fesetround(rcs[rc])) return 2;
            unsigned pc=pcs[pi];
            uint16_t cw=(uint16_t)((control()&~0x300u)|(pc<<8));
            random_state=seed;
            for(unsigned i=0;i<112;i++) {
                unsigned cat=i%14,neg=(i/14)&1,preset=(i/28)&1;
                uint16_t active=(uint16_t)(i<56?cw:cw&~1u);
                if(feclearexcept(FE_ALL_EXCEPT)) return 4;
                restore(active);
                generate(cat,neg);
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
