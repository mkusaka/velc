#define _GNU_SOURCE
#include <locale.h>
#include <regex.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <sys/mman.h>
#include <unistd.h>
static const char *ere[]={
 "é","(é+)","^.$","^(.)((é|猫)+)$","(é|猫){1,3}","(猫+)(é*)","é","🦊","^(é.)(猫?)$","(á|à)é","Δ","[é]","[à-ö]+",
 "[α-ω]+","[[:alpha:]]+","[[:digit:]]+","[^é]","[[:lower:]]+","[[:upper:]]+","^[^猫]*$","[^[:alpha:]]+","^([[:alpha:]]+)$",
 "(猫.)|猫", "^[[:space:]]+", "\\" "猫", "([^é][é])?"
};
static const char *bre[]={"é","^.$","\\(猫\\)é", "é\\{1,3\\}","[é 猫]","[[:alnum:]]*"};
static const char *text[]={"","é","É","猫","β","Ω","ω","Δ","δ","α","aé","猫éé","é","é猫","éÉ猫","猫éX猫","😸é猫","９","٢",
 "9","🐈","🦊","猫\né","\né","猫\n","é ","éééé","éééé猫","àé","öé","å","Å","\t猫","　猫","x🐈猫","xÉaé猫","🦊\n猫é","K"};
int main(void){
 if(!setlocale(LC_ALL,"C.UTF-8"))return 1;
 size_t page=(size_t)sysconf(_SC_PAGESIZE);
 char *m=mmap(0,4*page,PROT_NONE,MAP_PRIVATE|MAP_ANONYMOUS,-1,0);
 if(m==MAP_FAILED||mprotect(m,page,PROT_READ|PROT_WRITE)||mprotect(m+2*page,page,PROT_READ|PROT_WRITE))return 2;
 for(unsigned g=0;g<2;g++){
   const char *const *ps=g?bre:ere;
   for(unsigned i=0;i<(g?sizeof bre/sizeof *bre:sizeof ere/sizeof *ere);i++)for(unsigned f=0;f<8;f++){
     const size_t n=strlen(ps[i]);
     char *p=m+page-n-1;
     memcpy(p,ps[i],n+1);
     regex_t r;
     int code=regcomp(&r,p,(g?0:REG_EXTENDED)|(f&1?REG_ICASE:0)|(f&2?REG_NEWLINE:0)|(f&4?REG_NOSUB:0));
     if(code!=0)return 3;
     for(unsigned j=0;j<sizeof text/sizeof *text;j++)for(int e=0;e<4;e++){
       size_t k=strlen(text[j]);char *s=m+3*page-k-1;
       memcpy(s,text[j],k+1);
       regmatch_t cap[5];
       for(unsigned z=0;z<5;z++)cap[z]=(regmatch_t){-9,-9};
       int status=regexec(&r,s,5,cap,e);
       if(status!=0&&status!=REG_NOMATCH)return 4;
       for(unsigned z=0;z<5;z++){
         if(cap[z].rm_so>=0&&((unsigned long)cap[z].rm_so>k||
            (cap[z].rm_so<(long)k&&((unsigned char)s[cap[z].rm_so]&192)==128)))return 5;
         if(cap[z].rm_eo>=0&&((unsigned long)cap[z].rm_eo>k||
            (cap[z].rm_eo<(long)k&&((unsigned char)s[cap[z].rm_eo]&192)==128)))return 6;
       }
       printf("%u:%u:%u:%u:%d:%d",g,i,f,j,e,status);
       for(unsigned z=0;z<5;z++)printf(":%ld,%ld",cap[z].rm_so,cap[z].rm_eo);
       puts("");
     }
     regfree(&r);
   }
 }
 return munmap(m,4*page)!=0;
}
