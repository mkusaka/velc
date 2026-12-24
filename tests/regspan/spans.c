#define _GNU_SOURCE
#include <regex.h>
#include <locale.h>
#include <stdio.h>
#include <string.h>
#include <stdint.h>
#include <sys/mman.h>
#include <unistd.h>
static const char *p[]={"((猫)|é)(x)?","(é)([[:alpha:]]*)(🐈)?","^(猫)(é)(🐈)(x)(a)(b)$","(é|猫)+","^é(cat)?$","([α-ω]+)(Z)?","A",""};
static const char *s[]={"a猫x","éé🐈","猫é🐈xab","é猫猫","é","é猫x","βωZ","猫A","é猫","猫","x","", "猫A🐈é"};
static int observes(regex_t *r,const char *line,regmatch_t *end,size_t n,int flags){
    regmatch_t *m=end-n;
    m[-1]=(regmatch_t){-15,-19};
    for(size_t j=0;j<n;j++)m[j]=(regmatch_t){-21,-22};
    int status=regexec(r,line,n,m,flags);
    if((status!=0&&status!=REG_NOMATCH)||m[-1].rm_so!=-15||m[-1].rm_eo!=-19)return 1;
    printf("%d",status);
    for(size_t j=0;j<n;j++)printf(":%ld:%ld",m[j].rm_so,m[j].rm_eo);
    puts("");
    return 0;
}
int main(void){
    if(!setlocale(LC_ALL,"C.UTF-8"))return 1;
    size_t page=(size_t)sysconf(_SC_PAGESIZE);
    char *m=mmap(0,page*3,PROT_NONE,MAP_PRIVATE|MAP_ANONYMOUS,-1,0);
    if(m==MAP_FAILED||mprotect(m+page,page,PROT_READ|PROT_WRITE))return 2;
    regmatch_t *end=(regmatch_t*)(m+page*2);
    static const size_t count[]={0,1,2,6,16,17,25};
    for(unsigned i=0;i<sizeof p/sizeof *p;i++)for(unsigned n=0;n<2;n++){
       regex_t r;
       if(regcomp(&r,p[i],REG_EXTENDED|(n?REG_NOSUB:0)))return 3;
       for(unsigned j=0;j<sizeof s/sizeof *s;j++)for(unsigned c=0;c<sizeof count/sizeof *count;c++)for(int f=0;f<4;f++)
          if(observes(&r,s[j],end,count[c],f))return 4;
       regfree(&r);
    }
    return munmap(m,page*3)!=0;
}
