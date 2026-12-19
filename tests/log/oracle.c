#include <dlfcn.h>
#include <fenv.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
typedef double (*Entry)(double);
int main(int argc,char **argv){
 if(argc!=2)return 1;
 void*h=dlopen(argv[1],RTLD_NOW|RTLD_LOCAL); Entry p=h?(Entry)dlsym(h,"log"):0;
 if(!p)return 2;
 uint64_t u;static const int modes[]={FE_TONEAREST,FE_TOWARDZERO,FE_DOWNWARD,FE_UPWARD};
 while(scanf("%llx",(unsigned long long*)&u)==1){
   double d; memcpy(&d,&u,sizeof d);printf("%016llx",(unsigned long long)u);
   for(int i=0;i<4;i++){uint64_t v;if(fesetround(modes[i]))return 3;double y=p(d);memcpy(&v,&y,8);printf(" %016llx",(unsigned long long)v);}
   puts("");}
 return 0;
}
