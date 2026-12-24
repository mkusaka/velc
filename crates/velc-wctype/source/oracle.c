#include <stdint.h>
#include <stdio.h>
#include <wctype.h>
#define B(i,f) ((uint32_t)!!f(c) << (i))
int main(void) {
    for (uint32_t c=0;c<=0x10ffff;c++) {
        uint32_t a[]={B(0,iswalnum)|B(1,iswalpha)|B(2,iswblank)|B(3,iswcntrl)|B(4,iswdigit)|B(5,iswgraph)|B(6,iswlower)|B(7,iswprint)|B(8,iswpunct)|B(9,iswspace)|B(10,iswupper)|B(11,iswxdigit),towlower(c),towupper(c)};
        if(fwrite(a,sizeof(a),1,stdout)!=1)return 1;
    }
    return 0;
}
