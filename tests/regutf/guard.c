#define _GNU_SOURCE
#include <locale.h>
#include <regex.h>
/* As in musl 1.2.6, a back reference to a character of several bytes finds
   nothing, while one to a single byte in an ASCII subject does. */
int main(void){
    if(!setlocale(LC_ALL,"C.UTF-8"))return 1;
    regex_t r;
    if(regcomp(&r,"\\(é\\)\\1",0))return 2;
    regmatch_t m={-17,-17};
    if(regexec(&r,"aéé",1,&m,0)!=REG_NOMATCH||m.rm_so!=-17||m.rm_eo!=-17)return 3;
    regfree(&r);
    if(regcomp(&r,"\\(a\\)\\1",0))return 4;
    if(regexec(&r,"baa",1,&m,0)||m.rm_so!=1||m.rm_eo!=3)return 5;
    regfree(&r);
    return 0;
}
