#ifdef TEST_POSIX
#include <locale.h>
#endif
#include <monetary.h>
int main(void) {
    char out[30];
    if(strfmon(out,sizeof out,"%n",1.25)!=4 || out[0]!='1' || out[4]!=0)return 1;
#ifdef TEST_POSIX
    locale_t l=newlocale(LC_ALL_MASK,"C.UTF-8",(locale_t)0);
    if(!l || strfmon_l(out,sizeof out,l,"%6.2i",1.25)!=6||out[0]!=' '||out[5]!='5')return 2;
    freelocale(l);
#endif
    return 0;
}
