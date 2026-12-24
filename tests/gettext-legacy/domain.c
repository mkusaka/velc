#include <errno.h>
#include <libintl.h>
#include <locale.h>
#include <string.h>
extern char *__gettextdomain(void);
int main(void){
    errno=EDOM;
    char *d=__gettextdomain();
    if(!d||strcmp(d,"messages")||errno!=EDOM)return 1;
#ifdef DCONLY
    static const char key[]="synthetic-key";
    if(dcngettext(0,key,0,1,LC_MESSAGES)!=key||errno!=EDOM)return 2;
#endif
#ifdef STRONG
    if(textdomain(0)!=d||errno!=EDOM)return 3;
    char *p=textdomain("alpha"); if(!p||p!=__gettextdomain()||p!=textdomain(0)||strcmp(p,"alpha")||errno!=EDOM)return 4;
    char acceptable[256]; memset(acceptable,'b',255);acceptable[255]=0;
    if(textdomain(acceptable)!=p||strcmp(p,acceptable)||errno!=EDOM)return 5;
    char bad[257];memset(bad,'x',256);bad[256]=0;
    if(textdomain(bad)||errno!=EINVAL||__gettextdomain()!=p||strcmp(p,acceptable))return 6;
    errno=ERANGE;
    if(textdomain("")!=p||__gettextdomain()!=p||*p||errno!=ERANGE)return 7;
#endif
    return 0;
}
