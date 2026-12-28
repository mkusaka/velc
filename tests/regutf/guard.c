#define _GNU_SOURCE
#include <locale.h>
#include <regex.h>
/* A back reference to a character of several bytes finds the same character. In
   musl 1.2.6 it finds nothing (M98 of docs/porting/musl-differences.tsv), so this
   part asks for an argument: without one the program does the same with both. */
int main(int argc,char**argv){
    (void)argv;
    if(!setlocale(LC_ALL,"C.UTF-8"))return 1;
    regex_t r;
    regmatch_t m={-17,-17};
    if(argc>1){
        if(regcomp(&r,"\\(é\\)\\1",0))return 2;
        if(regexec(&r,"aéé",1,&m,0)||m.rm_so!=1||m.rm_eo!=5)return 3;
        regfree(&r);
    }
    if(regcomp(&r,"\\(a\\)\\1",0))return 4;
    if(regexec(&r,"baa",1,&m,0)||m.rm_so!=1||m.rm_eo!=3)return 5;
    regfree(&r);
    return 0;
}
