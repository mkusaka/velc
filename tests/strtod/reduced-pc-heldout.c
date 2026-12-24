#include <errno.h>
#include <fenv.h>
#include <locale.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <wchar.h>

static uint32_t seed;
static uint32_t next(void) {
    seed ^= seed << 13;
    seed ^= seed >> 17;
    seed ^= seed << 5;
    return seed;
}
static const unsigned pcs[] = {0,2,3};
static const int rcs[] = {FE_TONEAREST,FE_UPWARD,FE_DOWNWARD,FE_TOWARDZERO};
static const char *locales[] = {"C","C.UTF-8"};

static uint16_t control(void) {
    uint16_t v;
    __asm__ volatile("fnstcw %0":"=m"(v)::"memory");
    return v;
}
static void restore(uint16_t c) {
    __asm__ volatile("fldcw %0"::"m"(c):"memory");
}
static void generate(char *s, unsigned cat) {
    unsigned neg=next()%2;
    char *p=s;
    if (neg) *p++='-';
    int exp=0;
    unsigned nd=1, point=0;
    switch(cat) {
    case 0: nd=8+next()%73; point=1+next()%(nd-1); exp=(int)(next()%321)-160; break;
    case 1: nd=1+next()%8; point=nd; break;
    case 2: nd=1+next()%8; point=nd; exp=(int)(next()%19)-8; break;
    case 3: nd=2+next()%16; point=1+next()%(nd-1); exp=(int)(next()%15)-6; break;
    case 4: nd=18+next()%29; point=nd; exp=(int)(next()%345)-172; break;
    default: nd=17+next()%45; point=1; exp=(int)(next()%25)-12; break;
    }
    for (unsigned i=0;i<nd;i++) {
        if (i==point) *p++='.';
        *p++=(char)((i==0?'1':'0')+next()%(i==0?9:10));
    }
    if (cat==1) {
        *p++='.';
        unsigned k=1+next()%6;
        while (k--) *p++='0';
    }
    if (cat==2 && next()%2) {
        *p++='.';
        unsigned k=1+next()%7;
        while(k--) *p++='0';
    }
    if (cat!=1) snprintf(p,(size_t)(s+100-p),"e%d",exp);
    else *p=0;
}
int main(int argc,char **argv) {
    uint32_t initial=argc>1?(uint32_t)strtoul(argv[1],0,10):0x34a5b6f1u;
    uint16_t saved=control();
    unsigned rows=0;
    for (unsigned loc=0;loc<2;loc++) {
        if (!setlocale(LC_ALL,locales[loc])) return 1;
        for (unsigned pc=0;pc<3;pc++) for (unsigned rc=0;rc<4;rc++) {
            if (fesetround(rcs[rc])) return 2;
            uint16_t cw=(uint16_t)((control()&~0x300u)|(pcs[pc]<<8));
            restore(cw);
            seed=initial;
            for (unsigned i=0;i<300;i++) {
                char s[100],*end;
                wchar_t ws[100],*wend;
                unsigned cat=i%6;
                generate(s,cat);
                size_t n=strlen(s);
                for (size_t j=0;j<=n;j++) ws[j]=(unsigned char)s[j];
                for (unsigned op=0;op<4;op++) {
                    long double v;
                    int count=-1, rc_scan=1;
                    errno=91;
                    if (feclearexcept(FE_ALL_EXCEPT)) return 3;
                    if (i&1) {
                        if (feraiseexcept(FE_DIVBYZERO)) return 4;
                    }
                    switch(op) {
                    case 0: v=strtold(s,&end); count=(int)(end-s); break;
                    case 1: v=wcstold(ws,&wend); count=(int)(wend-ws); break;
                    case 2: rc_scan=sscanf(s,"%Lf%n",&v,&count); break;
                    default: rc_scan=swscanf(ws,L"%Lf%n",&v,&count); break;
                    }
                    int err=errno,flags=fetestexcept(FE_ALL_EXCEPT);
                    if (rc_scan!=1 || count!=(int)n || err!=91 || control()!=cw ||
                        ((i&1)&&!(flags&FE_DIVBYZERO))) return 5;
                    unsigned char bytes[10];
                    memcpy(bytes,&v,10);
                    printf("%u:%u:%u:%u:%03u:%u:%d:%d:%02x:",loc,pcs[pc],rc,cat,i,op,count,err,flags);
                    for (unsigned j=0;j<10;j++) printf("%02x",bytes[j]);
                    printf(":%s\n",s);
                    ++rows;
                }
            }
        }
    }
    restore(saved);
    printf("rows=%u\n",rows);
    return 0;
}
