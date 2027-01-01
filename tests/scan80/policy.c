#define _GNU_SOURCE 1
#include <stdio.h>
#include <stdlib.h>
#include <errno.h>
#include <fenv.h>
#include <stdint.h>
#include <string.h>
#include <unistd.h>
#ifndef EXACT_POLICY
#define EXACT_POLICY 0
#endif
static int cell(long double *value,uint64_t m,uint16_t e){
    uint64_t mant;
    uint16_t se;
    memcpy(&mant,value,8);
    memcpy(&se,(unsigned char *)value+8,2);
    return mant==m&&se==e;
}
int main(void){
    char edge[]="0x1.ffffffffffffffffp-16446!";
    char normal[]="0x1.0000000000000002p0";
    for(int kind=0;kind<2;kind++){
        FILE *file=0;
        if(kind) file=fmemopen(edge,sizeof(edge)-1,"r");
        if(kind&&!file)return 1;
        long double out=7.0L;
        unsigned char *bytes=(unsigned char *)&out;
        memset(bytes+10,0x58,6);
        int n=-1;
        if(fesetround(FE_UPWARD)||feclearexcept(FE_ALL_EXCEPT))return 2;
        errno=91;
        const int got=kind?fscanf(file,"%Lf%n",&out,&n):sscanf(edge,"%Lf%n",&out,&n);
        // The native bias sequence advances by two subnormal units here;
        // the exact value is just below the first unit and rounds up to it.
        if(got!=1||n!=(int)sizeof(edge)-2||!cell(&out,EXACT_POLICY?1:2,0)) return 3;
        for(unsigned j=10;j<16;j++)if(bytes[j]!=0x58)return 4;
        if(errno!=(EXACT_POLICY?ERANGE:91) ||
           fetestexcept(FE_ALL_EXCEPT)!=(FE_INEXACT|(EXACT_POLICY?FE_UNDERFLOW:0)))return 5;
        if(kind && (fgetc(file)!='!'||fclose(file)))return 6;
    }
    long double out=7.0L;
    int n;
    if(sscanf(normal,"%Lf%n",&out,&n)!=1||n!=(int)strlen(normal)||!cell(&out,0x8000000000000001ULL,0x3fff)) return 7;
    return 0;
}
