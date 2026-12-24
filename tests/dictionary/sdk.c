#include <iconv.h>
#include <locale.h>
#include <wctype.h>
int main(void){
    locale_t l=newlocale(LC_ALL_MASK,"C", (locale_t)0);
    if(!l||!wctype_l("alpha",l)||!wctrans_l("tolower",l))return 1;
    if(wctype_l("Alpha",l)||wctrans_l("toLOWER",l))return 2;
    freelocale(l);
    iconv_t d=iconv_open("UTF-16LE","utf-8");
    if(d==(iconv_t)-1)return 3;
    return iconv_close(d);
}
