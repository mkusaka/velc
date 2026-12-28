#include <locale.h>
#include <regex.h>
#include <stddef.h>
#include <stdio.h>
#include <stdlib.h>
#define CHECK(p) do { if (!(p)) { fprintf(stderr,"line %d\n",__LINE__); exit(97); } } while(0)
#include "wide.h"
static unsigned cases;
static void check(const char *pat,const char *sub,int flags,int want,long lo,long hi)
{
    regex_t r;
    regmatch_t m={-55,-77};
    CHECK(regcomp(&r,pat,REG_EXTENDED|flags)==0);
    int rc=regexec(&r,sub,1,&m,0);
    regfree(&r);
    CHECK(rc==want);
    if(!rc) CHECK(m.rm_so==lo && m.rm_eo==hi);
    else CHECK(m.rm_so==-55 && m.rm_eo==-77);
    ++cases;
}
int main(void)
{
    CHECK(setlocale(LC_ALL,"C"));
    for(unsigned b=128;b<=255;++b){
        char sub[]={'a',(char)b,'|','z',0};
        char lit[]={(char)b,0};
        char group[]={'[',(char)b,']',0};
        char excl[]={'[','^',(char)b,']',0};
        char errorcase[]={ (char)b,0 };
        check(lit,sub,0,0,1,2);
        check(lit,errorcase,REG_ICASE,0,0,1);
        check(group,sub,0,0,1,2);
        check(excl,errorcase,0,REG_NOMATCH,-1,-1);
        check("[|]",sub,0,0,2,3);
        check("[[:alpha:]]",errorcase,0,REG_NOMATCH,-1,-1);
        check("[[:print:]]",errorcase,0,REG_NOMATCH,-1,-1);
        check(".",errorcase,0,0,0,1);
        check("^[^[:alpha:]]$",errorcase,0,0,0,1);
        check("[z-\377]",errorcase,0,0,0,1);
    }
    check("^...$", "áb",0,0,0,3);
    check("東京","一東京山",0,0,3,9);
    check("[à-ö]","áb",0,0,0,1); /* v1.2.6 C locale: range over encoded bytes */
    CHECK(setlocale(LC_ALL,"C.UTF-8"));
    check("^..$","áb",0,0,0,3);
    check("^[[:alpha:]]+$","áb",0,0,0,3);
    check("^[à-ö]","áb",0,0,0,2);
    check("東京","一東京山",0,0,3,9);
    check(".","\377",0,REG_NOMATCH,-1,-1);
    CHECK(!wide());
    regex_t r;
    CHECK(regcomp(&r,"\377",REG_EXTENDED)==REG_BADPAT);
    printf("regex C opaque bytes and C.UTF-8 differential: %u matches, invalid UTF-8 rejected\n",cases);
}
