#define _GNU_SOURCE
#include <errno.h>
#include <fenv.h>
#include <stddef.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <wchar.h>
static unsigned rows;
static void check(int ok){if(!ok){fprintf(stderr,"float cut row %u failed\n",rows);exit(71);}}
static void reset(void){check(!feclearexcept(FE_ALL_EXCEPT));errno=79;}
static void line(unsigned kind,ptrdiff_t used,int error,int flags,uint64_t sig,unsigned high){
    printf("%u %td %d %02x %016llx %04x\n",kind,used,error,flags,(unsigned long long)sig,high);
    ++rows;
}
static void test(char *s){
    wchar_t wide[400];size_t length=strlen(s);
    check(length<400);
    for(size_t i=0;i<=length;i++)wide[i]=(unsigned char)s[i];
    char *a; wchar_t *b; unsigned sign;uint64_t sig;uint32_t small;
    reset();float f=strtof(s,&a);int e=errno;int x=fetestexcept(FE_ALL_EXCEPT);
    memcpy(&small,&f,4);line(0,a-s,e,x,small,0);
    reset();double d=strtod(s,&a);e=errno;x=fetestexcept(FE_ALL_EXCEPT);
    memcpy(&sig,&d,8);line(1,a-s,e,x,sig,0);
    reset();long double l=strtold(s,&a);e=errno;x=fetestexcept(FE_ALL_EXCEPT);
    memcpy(&sig,&l,8);sign=0;memcpy(&sign,(unsigned char *)&l+8,2);line(2,a-s,e,x,sig,sign);
    reset();f=wcstof(wide,&b);e=errno;x=fetestexcept(FE_ALL_EXCEPT);
    memcpy(&small,&f,4);line(3,b-wide,e,x,small,0);
    reset();d=wcstod(wide,&b);e=errno;x=fetestexcept(FE_ALL_EXCEPT);
    memcpy(&sig,&d,8);line(4,b-wide,e,x,sig,0);
    reset();l=wcstold(wide,&b);e=errno;x=fetestexcept(FE_ALL_EXCEPT);
    memcpy(&sig,&l,8);sign=0;memcpy(&sign,(unsigned char *)&l+8,2);line(5,b-wide,e,x,sig,sign);
}
int main(void){
    int modes[]={FE_TONEAREST,FE_DOWNWARD,FE_UPWARD,FE_TOWARDZERO};
    unsigned positions[]={17,18,23,31,32,33,47,48,49,63,64,65,80,95,127,128,129,190,255,299};
    struct seed {unsigned half; char digit;} seeds[]={{5,'1'},{13,'8'},{15,'1'}};
    int exponents[]={-17,0,9};
    for(unsigned m=0;m<4;m++){
      check(!fesetround(modes[m]));
      // 2^192 + 1: the only discarded bit is in the skipped low word.
      char *end;
      reset();
      double d=strtod("6277101735386680763835789423207666416102355444464034512897",&end);
      check(!*end && d==(modes[m]==FE_UPWARD ? 0x1.0000000000001p192 : 0x1p192));
      for(unsigned neg=0;neg<2;neg++)
      for(unsigned p=0;p<sizeof seeds/sizeof *seeds;p++)
      for(unsigned q=0;q<sizeof positions/sizeof *positions;q++)
      for(unsigned w=0;w<sizeof exponents/sizeof *exponents;w++)
      for(unsigned sticky=0;sticky<2;sticky++){
        char input[400];int a=snprintf(input,sizeof input,"%s0x1.",neg?"-":"");
        check(a==4||a==5);
        unsigned id=positions[q];
        memset(input+a,'0',id+1);
        input[a+seeds[p].half]=seeds[p].digit;
        if(sticky)input[a+id]='1';
        snprintf(input+a+id+1,sizeof input-a-id-1,"p%+d!",exponents[w]);
        test(input);
      }
    }
    printf("rows=%u\n",rows);
    return 0;
}
