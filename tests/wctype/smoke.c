#define _GNU_SOURCE
#include <wctype.h>
#include <wchar.h>
#include <locale.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
static uint64_t hash=14695981039346656037ULL;
static void push(uint32_t c){hash^=c;hash*=1099511628211ULL;}
int main(void) {
    const char *locales[]={"C","C.UTF-8"};
    const char *names[]={"alnum","alpha","blank","cntrl","digit","graph","lower","print","punct","space","upper","xdigit"};
    int (*f[])(wint_t)={iswalnum,iswalpha,iswblank,iswcntrl,iswdigit,iswgraph,iswlower,iswprint,iswpunct,iswspace,iswupper,iswxdigit};
    int (*fl[])(wint_t,locale_t)={iswalnum_l,iswalpha_l,iswblank_l,iswcntrl_l,iswdigit_l,iswgraph_l,iswlower_l,iswprint_l,iswpunct_l,iswspace_l,iswupper_l,iswxdigit_l};
    for(unsigned j=0;j<2;j++){
        if(!setlocale(LC_CTYPE,locales[j])) return 90;
        locale_t l=newlocale(LC_CTYPE_MASK,locales[1-j],0);
        if(!l)return 91;
        for(unsigned b=0;b<256;++b){wint_t c=btowc(b);push(c);push((uint32_t)wctob(c));}
        if(btowc(EOF)!=WEOF || wctob(WEOF)!=EOF)return 92;
        wctype_t t[12];
        for(unsigned i=0;i<12;i++){t[i]=wctype(names[i]);if(!t[i]||wctype_l(names[i],l)!=t[i])return 93;}
        wctrans_t a=wctrans("toupper"),b=wctrans("tolower");
        if(!a||!b||wctrans_l("toupper",l)!=a||wctrans_l("tolower",l)!=b||wctrans("other")||wctype("other"))return 94;
        for(uint32_t c=0;c<0x110000;c++){
            unsigned mask=0;
            for(unsigned i=0;i<12;i++){
                int yes=!!f[i](c);
                if(!!fl[i](c,l)!=yes || !!iswctype(c,t[i])!=yes || !!iswctype_l(c,t[i],l)!=yes)return 95;
                mask |= (unsigned)yes<<i;
            }
            wint_t low=towlower(c),up=towupper(c);
            if(low!=towlower_l(c,l)||up!=towupper_l(c,l)||low!=towctrans(c,b)||up!=towctrans_l(c,a,l))return 96;
            push(mask);push(low);push(up);push((uint32_t)wctob(c));
        }
        for(uint32_t k=0,c=0x110000;k<250;k++,c+=0x01010f0bu){
            for(unsigned i=0;i<12;i++)push(!!f[i](c));
            push(towlower(c));push(towupper(c));
        }
        freelocale(l);
    }
    printf("%016llx\n",(unsigned long long)hash);
    return 53;
}
