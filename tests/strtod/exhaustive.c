#include <stdint.h>
#include <stdlib.h>
#include <unistd.h>
#include <errno.h>
#include <fenv.h>
static char *format(char *tail,uint32_t u,int neg){
  *tail=0;
  char *p=tail;
  do{*--p=(char)('0'+u%10);u/=10;}while(u);
  if(neg)*--p='-';
  return p;
}
int main(void){
  const int modes[]={FE_TONEAREST,FE_DOWNWARD,FE_UPWARD,FE_TOWARDZERO};
  uint32_t delta=0;
  for(uint32_t q=0;q<=16777216;q++){
    const int m=(int)(q&3),neg=(q>>2)&1;
    char b[20],*end=0;
    char *s=format(b+19,q,neg);
    if(fesetround(modes[m]) || feclearexcept(FE_ALL_EXCEPT)) return 1;
    errno=91;
    union { float f; uint32_t b; } a={strtof(s,&end)},x={(float)q};
    delta|=(a.b^(x.b^((uint32_t)neg<<31)));
    if(end!=b+19 || errno!=91 || fetestexcept(FE_ALL_EXCEPT)) return 2;
    union { double d; uint64_t b; } c={strtod(s,&end)},y={(double)q};
    if(c.b!=(y.b^((uint64_t)neg<<63)) || end!=b+19 || errno!=91 || fetestexcept(FE_ALL_EXCEPT)) return 3;
  }
  return delta!=0;
}
