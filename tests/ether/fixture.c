#include <stddef.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <errno.h>
#include <string.h>
#include <netinet/ether.h>
#include <netinet/in.h>
#ifdef __cplusplus
#define SA static_assert
#define ALIGN alignof
#else
#define SA _Static_assert
#define ALIGN _Alignof
#endif
SA(sizeof(struct ether_addr)==6 && ALIGN(struct ether_addr)==1,"Ether ABI");
SA(sizeof(struct ether_header)==14 && ALIGN(struct ether_header)==2,"Ether header ABI");
SA(offsetof(struct ether_header,ether_type)==12,"Ether header type offset");
SA(sizeof(struct in6_addr)==16 && ALIGN(struct in6_addr)==4,"IPv6 ABI");
SA(ETH_ALEN==6,"Ether length");
static void must(int x) { if (!x) abort(); }
static void bytes(const void *p, size_t n) { must(fwrite(p,1,n,stdout)==n); }
static void test(const char *s)
{
    struct { unsigned char left; struct ether_addr e; unsigned char right; } b;
    memset(&b,0xa5,sizeof b);
    errno=71;
    struct ether_addr *a=ether_aton_r(s,&b.e);
    int err=errno;
    must((!a || a==&b.e) && b.left==0xa5 && b.right==0xa5);
    if(!a) for (int i=0;i<6;i++) must(b.e.ether_addr_octet[i]==0xa5);
    unsigned char row[2]={(unsigned char)!!a,(unsigned char)err};
    bytes(row,sizeof row); bytes(&b,sizeof b);
}
int main(void)
{
    const struct in6_addr any=IN6ADDR_ANY_INIT, loop=IN6ADDR_LOOPBACK_INIT;
    must((((uintptr_t)&in6addr_any | (uintptr_t)&in6addr_loopback)&3)==0);
    must(!memcmp(&any,&in6addr_any,16) && !memcmp(&loop,&in6addr_loopback,16));
    bytes(&in6addr_any,16);bytes(&in6addr_loopback,16);
    static const char *special[]={
        "",":",":::::","::::::","1:2:3:4:5:","1:2:3:4:5:6","1:2:3:4:5:6:",
        ": 1:+0x2:-0:00ff:","0x:0:0:0:0:0","0XFF:01:0:0:0:0","0x0:0:0:0:0:0",
        "100:0:0:0:0:0","ff:0:0:0:0:ff ","1-2:3:4:5:6:7",
        "00000000000000000000000FF:0:0:0:0:0","10000000000000000:0:0:0:0:0",
        "-FFFFFFFFFFFFFFFF:0:0:0:0:0","-FFFFFFFFFFFFFF01:0:0:0:0:0",
        "1:2:3:4:5:\t","1:2:3:4:5:\r0", "1:2:3:4:5:\xff"
    };
    for (size_t i=0;i<sizeof special/sizeof *special;i++)test(special[i]);
    for(unsigned i=0;i<65536;i++) {
        struct ether_addr a,b;
        for(unsigned k=0;k<6;k++)a.ether_addr_octet[k]=(unsigned char)((i>>(k%2*8))+39*k);
        char buf[20]="";
        buf[0]=buf[19]='!';
        errno=70;
        must(ether_ntoa_r(&a,buf+1)==buf+1 && errno==70 && buf[0]=='!' && buf[19]=='!');
        must(ether_aton_r(buf+1,&b)==&b && !memcmp(&a,&b,6));
        bytes(buf,sizeof buf);
        if(!(i%16)){
            char text[96];
            int n=snprintf(text,sizeof text," %s0x%X:%s%X:3:4:5:%s",
                           i&16?"+":"-",i>>3,i&32?"-":"",i>>5,i&64?"":"ff");
            must(n>=0 && (size_t)n<sizeof text);
            test(text);
        }
    }
    struct ether_addr *a=ether_aton("00:01:02:03:04:05");
    must(a!=NULL);
    char *b=ether_ntoa(a);
    must(b && !strcmp(b,"00:01:02:03:04:05"));
    must(ether_aton("junk")==NULL && !strcmp(b,"00:01:02:03:04:05") && a->ether_addr_octet[5]==5);
    must(ether_aton("01:02:03:04:05:06")==a && a->ether_addr_octet[5]==6);
    must(ether_ntoa(a)==b && !strcmp(b,"01:02:03:04:05:06"));
    union { struct ether_addr e; char buf[32]; } alias;
    memset(&alias,0xa5,sizeof alias);
    memcpy(alias.buf,"01:02:03:04:05:06",18);
    must(ether_aton_r(alias.buf,&alias.e)==&alias.e);
    bytes(alias.buf,sizeof alias);
    for(unsigned i=0;i<8;i++){
        memset(alias.buf,0xa5,sizeof alias);
        for(unsigned j=0;j<6;j++)alias.e.ether_addr_octet[j]=(unsigned char)(16*j+3);
        must(ether_ntoa_r(&alias.e,alias.buf+i)==alias.buf+i);
        bytes(alias.buf,sizeof alias);
    }
    return 0;
}
