#define _GNU_SOURCE
#include <errno.h>
#include <fenv.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
static const char *inputs[]={
#include "divfive-cases.h"
};
static unsigned rows;
static void check(int ok){if(!ok){fprintf(stderr,"divfive row %u failed\n",rows);exit(71);}}
int main(void){
    const int m[]={FE_TONEAREST,FE_DOWNWARD,FE_UPWARD,FE_TOWARDZERO};
    for(unsigned mode=0;mode<4;mode++){
      check(!fesetround(m[mode]));
      for(unsigned i=0;i<sizeof inputs/sizeof *inputs;i++){
        for(unsigned neg=0;neg<2;neg++){
            char b[400],*end;
            int n=snprintf(b,sizeof b,"%s%s!",neg?"-":"",inputs[i]);check(0<n&&n<(int)sizeof b);
            feclearexcept(FE_ALL_EXCEPT);errno=73;
            double d=strtod(b,&end);
            int e=errno,f=fetestexcept(FE_ALL_EXCEPT);uint64_t bits;
            memcpy(&bits,&d,8);check(*end=='!');
            int consumed=-1;
            feclearexcept(FE_ALL_EXCEPT);errno=73;
            int rc=sscanf(b,"%*lf%n",&consumed);
            int se=errno,sf=fetestexcept(FE_ALL_EXCEPT);
            check(rc==0 && consumed==n-1);
            printf("%u:%u:%u:%016llx:%d:%02x:%d:%02x\n",mode,i,neg,(unsigned long long)bits,e,f,se,sf);rows++;
        }
      }
    }
    printf("rows=%u\n",rows);
    return 0;
}
