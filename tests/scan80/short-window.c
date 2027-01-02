#define _GNU_SOURCE
#include <errno.h>
#include <fenv.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <wchar.h>

int main(void)
{
    static const struct { const char *head, *tail; size_t zeroes; } inputs[] = {
        {"1.", "!", 814}, {"1.", "!", 816}, {"1.", "!", 1000},
        {"12345678.", "!", 1000}, {"123456789.", "!", 1000},
        {"12345678.", "e-1!", 1000}, {"1.", "e8!", 1000},
        {"1.", "e16!", 1000}, {"1.", "e17!", 1000}, {"1.", "1!", 1000},
        {"1.", "1!", 18500},
        {"0.00123456789", "e-19!", 0}, {"8192", "e-27!", 0},
        {"9.8", "e1000000!", 0}, {"9.8", "e-1000000!", 0},
        {"inf", "!", 0}, {"nan", "!", 0},
    };
    static const int mode[] = {FE_TONEAREST, FE_DOWNWARD, FE_UPWARD, FE_TOWARDZERO};
    static const unsigned pc[] = {0, 0x200, 0x300};
    static char input[18600];
    static wchar_t wide[18600];
    for (size_t k=0; k<sizeof inputs/sizeof *inputs; ++k) for (unsigned neg=0; neg<2; ++neg) {
        size_t h=strlen(inputs[k].head), z=inputs[k].zeroes;
        if (neg) input[0]='-';
        memcpy(input+neg,inputs[k].head,h);
        memset(input+neg+h,'0',z);
        strcpy(input+neg+h+z,inputs[k].tail);
        size_t n=strlen(input);
        for (size_t i=0;i<=n;++i) wide[i]=(unsigned char)input[i];
        for (unsigned p=0;p<3;++p) for (unsigned m=0;m<4;++m) for (unsigned op=0;op<3;++op) {
            FILE *file=op==1 ? fmemopen(input,n,"r") : 0;
            if ((op==1 && !file) || fesetround(mode[m]) || feclearexcept(FE_ALL_EXCEPT)) return 1;
            unsigned short cw,after,sw;
            unsigned mx;
            __asm__ volatile("fnstcw %0":"=m"(cw));
            cw=(cw&~0x300u)|pc[p];
            __asm__ volatile("fldcw %0"::"m"(cw):"memory");
            int used=-1;
            long double out=0;
            errno=91;
            int got=op==1 ? fscanf(file,"%Lf%n",&out,&used) : op==2 ? swscanf(wide,L"%Lf%n",&out,&used) : sscanf(input,"%Lf%n",&out,&used);
            int err=errno, flags=fetestexcept(FE_ALL_EXCEPT);
            __asm__ volatile("fnstcw %0; fnstsw %1; stmxcsr %2":"=m"(after),"=am"(sw),"=m"(mx));
            if(got!=1 || used!=(int)n-1 || after!=cw || (file && (fgetc(file)!='!' || fclose(file)))) return 2;
            uint64_t mant;
            uint16_t se;
            memcpy(&mant,&out,8);
            memcpy(&se,(char *)&out+8,2);
            printf("%zu:%u:%u:%u:%u %04x:%016llx %d %d %x %x %x\n",k,neg,p,m,op,se,(unsigned long long)mant,used,err,flags,sw&63u,mx&63u);
        }
    }
    return 0;
}
