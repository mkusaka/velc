#define _GNU_SOURCE
#include <glob.h>
#include <locale.h>
#include <stdio.h>
#include <string.h>
static const char *patterns[]={"?","??","*","é","[é]","[a-z]","[à-ö]","[[:alpha:]]","[[:digit:]]","[!é]","[^α-ω]","*猫*",
 "[[:upper:]]","[[:lower:]]","[[:blank:]]","[[:graph:]]","[[:print:]]","[[:punct:]]","[","[é","é*/?","?/猫/","?/*",".*","./?","./?/","\\é","dir\\[?","*/*/*","?????????","root//??"};
int main(void){
 const int flags[]={0,GLOB_PERIOD,GLOB_NOESCAPE,GLOB_NOCHECK,GLOB_ERR,GLOB_MARK,GLOB_DOOFFS,GLOB_PERIOD|GLOB_MARK};
 for(unsigned loc=0;loc<2;loc++){
   if(!setlocale(LC_ALL,loc?"C.UTF-8":"C"))return 1;
   for(unsigned p=0;p<sizeof patterns/sizeof *patterns;p++)for(unsigned f=0;f<sizeof flags/sizeof *flags;f++){
      glob_t g={0}; int r=glob(patterns[p],flags[f],0,&g);
      printf("%u:%u:%u:%d:%zu",loc,p,f,r,g.gl_pathc);
      if(!r)for(size_t j=0;j<g.gl_pathc;j++)printf(":%s",g.gl_pathv[j]);
      if(!r)globfree(&g);
      puts("");
   }
 }
}
