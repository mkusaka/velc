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
static void generate(char *s, unsigned cat, unsigned i) {
    static const char *const witnesses[]={
        "1e241","1e-241","1e4932","1e4933","1e-4932","1e-4950","1e-4951",
        "3.362103143112093506262677817321752603e-4932",
        "1.189731495357231765085759326628007016e4932",
        "3.645199531882474602528405933619419816e-4951"
    };
    char *p=s;
    if((i/8)&1) *p++='-';
    if (cat==7) {
        strcpy(p,witnesses[(i/16)%10]);
        return;
    }
    if (cat==6 && ((i/16)&1)) {
        memcpy(p,"8191999.",8);
        p+=8;
        for (unsigned j=0;j<112;j++) *p++='0';
        memcpy(p,"e3",3);
        return;
    }
    int exp=0;
    unsigned nd, point;
    switch(cat) {
    case 0: nd=102+next()%58; point=1+next()%8; exp=(int)(next()%3)-1; break;
    case 1: nd=180+next()%140; point=1+next()%12; exp=(int)(next()%101)-50; break;
    case 2: nd=1+next()%18; point=1; exp=241+(int)(next()%4360); break;
    case 3: nd=1+next()%18; point=1; exp=-241-(int)(next()%4360); break;
    case 4: nd=1+next()%22; point=1; exp=4929+(int)(next()%7); break;
    case 5: nd=1+next()%24; point=1; exp=-4925-(int)(next()%34); break;
    default:
        nd=321; point=1; exp=(int)(next()%81)-40;
        break;
    }
    for(unsigned j=0;j<nd;j++) {
        if(j==point) *p++='.';
        *p++=(char)((j==0?'1':'0')+next()%(j==0?9:10));
    }
    if(snprintf(p,(size_t)(s+400-p),"e%d",exp)<0) abort();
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
            for (unsigned i=0;i<96;i++) {
                char s[400],*end;
                wchar_t ws[400],*wend;
                unsigned cat=i%8;
                generate(s,cat,i);
                size_t n=strlen(s);
                for (size_t j=0;j<=n;j++) ws[j]=(unsigned char)s[j];
                for (unsigned op=0;op<4;op++) {
                    long double v;
                    int count=-1, rc_scan=1;
                    errno=91;
                    if (feclearexcept(FE_ALL_EXCEPT)) return 3;
                    if (i&16) {
                        if (feraiseexcept(FE_DIVBYZERO)) return 4;
                    }
                    switch(op) {
                    case 0: v=strtold(s,&end); count=(int)(end-s); break;
                    case 1: v=wcstold(ws,&wend); count=(int)(wend-ws); break;
                    case 2: rc_scan=sscanf(s,"%Lf%n",&v,&count); break;
                    default: rc_scan=swscanf(ws,L"%Lf%n",&v,&count); break;
                    }
                    int err=errno,flags=fetestexcept(FE_ALL_EXCEPT);
                    if (rc_scan!=1 || count!=(int)n || control()!=cw ||
                        ((i&16)&&!(flags&FE_DIVBYZERO))) return 5;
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
