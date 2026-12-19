#include <arpa/nameser.h>
int main(void){
    unsigned char b[NS_INT16SZ+NS_INT32SZ], *p=b;
    unsigned u16;
    unsigned long u32;
    NS_PUT16(0x1122,p);
    NS_PUT32(0x33445566ul,p);
    if(p!=b+6)return 1;
    p=b;
    NS_GET16(u16,p);
    NS_GET32(u32,p);
    return p!=b+6||u16!=0x1122u||u32!=0x33445566ul;
}
