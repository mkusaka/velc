#define _GNU_SOURCE
#include <errno.h>
#include <fenv.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <wchar.h>

static uint32_t state;
static unsigned pick(unsigned n) {
    state ^= state << 13;
    state ^= state >> 17;
    state ^= state << 5;
    return state % n;
}
static void input(char *s, unsigned i) {
    static const int edges[] = {-16574,-16573,-16446,-16445,-16383,-16382,-1203,-1202,-1077,-1075,-1074,-1022,-278,-277,-152,-150,-149,-126,-1,0,1,126,127,128,149,150,1022,1023,1024,1074,1075,16382,16383,16384,16445,16446};
    static const char digits[] = "0123456789aBcDeF";
    state = 0x9e3779b9u * (i+1);
    char *p=s;
    if (!(i%7)) *p++=' ';
    if (i%2) *p++='-';
    else if (!(i%3)) *p++='+';
    *p++='0'; *p++=i%5 ? 'x' : 'X';
    unsigned n = i%7<5 ? 1+pick(22) : 1+pick(100);
    unsigned point = pick(n+3), flavor = i%9;
    for (unsigned j=0; j<=n; ++j) {
        if (j==point) *p++='.';
        if (j==n) break;
        unsigned d=pick(16);
        if (flavor==0) d = j==0 ? 1 : d%2;
        if (flavor==1) d = j==0 ? 1 : 0;
        if (flavor==2) d = j<16 ? 15 : 0;
        if (flavor==3) d = j==0 ? 8 : j==16 ? 1 : j==17 ? d%2 : 0;
        if (flavor==4) d = j<n/2 ? 0 : d;
        *p++=digits[d];
    }
    if (!(i%32)) {*p++='p'; *p++='-';}
    else if (i%7) {
        int e=edges[pick(sizeof edges/sizeof *edges)]+(int)pick(11)-5;
        if (!(i%29)) e=pick(2) ? 1000000 : -1000000;
        p+=sprintf(p,"%c%+d",i%2?'p':'P', e);
    }
    *p++='!'; *p=0;
}

struct row { uint64_t a; uint32_t b; int end, err, flags; };
static int run(unsigned first, unsigned last, int all) {
    char s[128]; wchar_t w[128];
    unsigned short saved,cw;
    const int modes[]={FE_TONEAREST,FE_DOWNWARD,FE_UPWARD,FE_TOWARDZERO};
    __asm__ volatile("fnstcw %0":"=m"(saved)::"memory");
    for (unsigned i=first; i<last; ++i) {
        input(s,i);
        for(size_t j=0;j<=strlen(s);++j) w[j]=(unsigned char)s[j];
        for (unsigned rc=0;rc<4;++rc) {
            if (fesetround(modes[rc])) return 2;
            __asm__ volatile("fnstcw %0":"=m"(cw)::"memory");
            unsigned pc = all ? (i%3==0 ? 0 : i%3==1 ? 2 : 3) : 3;
            cw=(uint16_t)((cw&~0x300u)|(pc<<8));
            __asm__ volatile("fldcw %0"::"m"(cw):"memory");
            for (unsigned e=0;e<6;++e) {
                char *end; wchar_t *wend;
                struct row r={0};
                if (feclearexcept(FE_ALL_EXCEPT)) return 3;
                if (!(i%11) && feraiseexcept(FE_DIVBYZERO)) return 3;
                errno=91;
                if(e%3==0) { float v=e<3 ? strtof(s,&end) : wcstof(w,&wend); memcpy(&r.a,&v,4); }
                else if(e%3==1) { double v=e<3 ? strtod(s,&end) : wcstod(w,&wend); memcpy(&r.a,&v,8); }
                else { long double v=e<3 ? strtold(s,&end) : wcstold(w,&wend); memcpy(&r.a,&v,8); memcpy(&r.b,(char *)&v+8,2); }
                r.err=errno; r.flags=fetestexcept(FE_ALL_EXCEPT); r.end=e<3 ? end-s : wend-w;
                if (last==first+1) printf("%u %u %u %s %016llx %04x %d %d %x\n",i,rc,e,s,(unsigned long long)r.a,r.b,r.end,r.err,r.flags);
                else if (fwrite(&r,sizeof r,1,stdout)!=1) return 4;
            }
        }
    }
    __asm__ volatile("fldcw %0"::"m"(saved):"memory");
    return 0;
}
int main(int argc,char **argv) {
    return argc==4 ? run((unsigned)atoi(argv[1]),(unsigned)atoi(argv[2]),atoi(argv[3])) : 1;
}
