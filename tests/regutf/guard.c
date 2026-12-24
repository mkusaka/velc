#define _GNU_SOURCE
#include <locale.h>
#include <regex.h>
/* A back reference compares characters, as in musl. */
int main(void){
    if(!setlocale(LC_ALL,"C.UTF-8"))return 1;
    regex_t r;
    if(regcomp(&r,"\\(é\\)\\1",0))return 2;
    regmatch_t m={-17,-17};
    if(regexec(&r,"aéé",1,&m,0)||m.rm_so!=1||m.rm_eo!=5)return 3;
    if(regexec(&r,"éè",1,&m,0)!=REG_NOMATCH)return 4;
    regfree(&r);
    return 0;
}
