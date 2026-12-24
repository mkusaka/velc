#include <libintl.h>
#include <locale.h>
int main(void) {
    char *(*one)(const char *,const char *,int)=dcgettext;
    char *(*two)(const char *,const char *,const char *,unsigned long,int)=dcngettext;
    if(!textdomain("fruit")||!bindtextdomain("fruit","one")||!setlocale(LC_ALL,"C.UTF-8"))return 1;
    if(one("fruit","hello",LC_CTYPE)[0]!='r')return 2;
    if(two("fruit","one","many",3,LC_CTYPE)[4]!='f')return 3;
    return gettext("hello")[0]!='h';
}
