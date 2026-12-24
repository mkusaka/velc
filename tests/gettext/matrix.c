#define _GNU_SOURCE
#include <errno.h>
#include <libintl.h>
#include <locale.h>
#include <stdio.h>
#include <string.h>
#include <stdint.h>
static int out(const char *s){int e=errno;return printf("%d:%s\n",e,s?s:"<NULL>")<0;}
int main(void){
 errno=79;
 if(out(textdomain(0))||out(textdomain("fruit"))||out(bindtextdomain("fruit",0)))return 1;
 char *domain_ptr=textdomain("different");
 if(!domain_ptr||domain_ptr!=textdomain("fruit")||strcmp(domain_ptr,"fruit"))return 14;
 if(out(bind_textdomain_codeset("fruit","utf-8")))return 2;
 errno=79;
 if(out(bind_textdomain_codeset("fruit","latin1")))return 3;
 errno=79;
 if(out(bindtextdomain("fruit","one"))||out(bindtextdomain("fruit",0)))return 4;
 for(unsigned l=0;l<2;l++){
   if(!setlocale(LC_ALL,l?"C.UTF-8":"C"))return 5;
   if(out(gettext("hello"))||out(dgettext("fruit","hello"))||
       out(dcgettext("fruit","hello",LC_NUMERIC))||out(dcgettext("fruit","hello",LC_CTYPE))||
       out(dcgettext("other","hello",LC_CTYPE)))return 6;
   for(unsigned k=0;k<256;k++){
     errno=87;
     unsigned long n=(k==255)?UINT64_MAX:k;
     if(out(dcngettext("fruit","one","many",n,LC_CTYPE))||
        out(dcngettext(0,"item","items",n,LC_CTYPE))||
        out(ngettext("item","items",n))||out(dngettext("fruit","one","many",n)))return 7;
   }
 }
 if(out(bindtextdomain("fruit","two")))return 8;
 for(unsigned i=0;i<101;i++)if(out(dcngettext("fruit","one","many",i,LC_CTYPE)))return 9;
 if(out(bindtextdomain("fruit","one"))||out(dcgettext("fruit","hello",LC_CTYPE)))return 10;
 if(out(bindtextdomain("fruit","three")))return 11;
 for(unsigned i=0;i<101;i++)if(out(dcngettext("fruit","one","many",i,LC_CTYPE)))return 12;
 locale_t c=newlocale(LC_CTYPE_MASK,"C",0);
 if(!c||!uselocale(c)||out(dcgettext("fruit","hello",LC_CTYPE)))return 13;
 uselocale(LC_GLOBAL_LOCALE);freelocale(c);
 return 0;
}
