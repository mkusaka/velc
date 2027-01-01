#define _GNU_SOURCE
#include <errno.h>
#include <fenv.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
int main(void) {
    char text[]="0x1.ffffffffffffffffp-16446!";
    for(int kind=0;kind<2;++kind) {
        FILE *file=kind ? fmemopen(text,sizeof(text)-1,"r") : 0;
        if(kind&&!file)return 1;
        long double x=7;
        int used=-1;
        if(fesetround(FE_UPWARD)||feclearexcept(FE_ALL_EXCEPT))return 2;
        errno=91;
        int got=kind?fscanf(file,"%Lf%n",&x,&used):sscanf(text,"%Lf%n",&x,&used);
        int error=errno, flags=fetestexcept(FE_ALL_EXCEPT);
        uint64_t mant; uint16_t se;
        memcpy(&mant,&x,8);memcpy(&se,(char *)&x+8,2);
        printf("%d %d %d %04x:%016llx errno=%d flags=%x\n",kind,got,used,se,(unsigned long long)mant,error,flags);
        if(kind && fclose(file))return 4;
    }
}
