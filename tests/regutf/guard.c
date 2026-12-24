#define _GNU_SOURCE
#include <locale.h>
#include <regex.h>
int main(void){
    if(!setlocale(LC_ALL,"C.UTF-8"))return 1;
    regex_t r;
    if(regcomp(&r,"\\(é\\)\\1",0))return 2;
    regmatch_t m={-17,-17};
    if(regexec(&r,"éé",1,&m,0)!=REG_ENOSYS||m.rm_so!=-17||m.rm_eo!=-17)return 3;
    regfree(&r);
    return 0;
}
