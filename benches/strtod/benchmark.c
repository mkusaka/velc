#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
static const char *const input[][8]={
 {"1","2","-3","0"," \t7","+8","9!","-0"},
 {"16777216","12345678","9912111","-11111112"," 0123456","9999999!","+1000000","00040000"},
 {"3.14159","-0.03125","1.00002",".13","4.24e-5","-1.2e-25","12345678.54321","123.2e10"},
 {"1e6","0x1p4","45e13","0x15.4p-2","0x1.9999999999999p-4","10e-30","0x1","41e+15"},
 {"Inf","NaN","infinity","  nan(a)","","2","+.f","-Infinity"},
};
static uint64_t tsc(void) {
  unsigned lo,hi,aux;
  __asm__ volatile("lfence; rdtscp; lfence":"=a"(lo),"=d"(hi),"=c"(aux)::"memory");
  return ((uint64_t)hi<<32)|lo;
}
#define MEASURE(field, invoke) do { \
  uint64_t begin=tsc(); \
  for(unsigned j=0;j<loops;++j){ \
    char *end;const char *in=input[i][j%8]; \
    union {double d;float f;uint64_t b;} pack={.b=0}; \
    pack.field=(invoke);sum+=pack.b+(uint64_t)(end-in); \
  } \
  uint64_t ticks=tsc()-begin; \
  printf("%u %c %llu %u %llu\n",i,#field[0],(unsigned long long)ticks,loops,(unsigned long long)sum); \
  } while (0)
int main(void) {
  const unsigned loops=400000;
  uint64_t sum=0;
  for(unsigned i=0;i<sizeof(input)/sizeof(input[0]);i++) {
    MEASURE(d,strtod(in,&end));
    MEASURE(f,strtof(in,&end));
  }
}
