#define _GNU_SOURCE
#include <netdb.h>
#include <errno.h>
#include <stdint.h>
#include <stddef.h>
#include <stdio.h>
typedef void(*entry)(void);
static entry volatile e[]={(entry)sethostent,(entry)setnetent,(entry)endhostent,(entry)endnetent,(entry)gethostent,(entry)getnetent,(entry)getnetbyname,(entry)getnetbyaddr,(entry)setservent,(entry)getservent,(entry)endservent};
int main(void){
 for(unsigned i=0;i<11;i++)for(unsigned j=0;j<i;j++)if((e[i]==e[j])!=((i==1&&j==0)||(i==3&&j==2)))return 2;
 unsigned n=0;
 for(int epoch=0;epoch<3;epoch++){
   setprotoent(0);struct protoent *p=getprotoent();if(!p)return 3;int first=p->p_proto;
   for(unsigned i=0;i<256;i++){
    errno=117;h_errno=47;const int mode=(i%3==0?-1:i%3==1?0:1);
    sethostent(mode);setnetent(mode);setservent(mode);
    if(gethostent()||getnetent()||getservent()||getnetbyname(i%2?"fixture.invalid":"")||getnetbyaddr((uint32_t)i*0x10203,i%2?AF_INET:AF_INET6))return 4;
    endhostent();endnetent();endservent();if(errno!=117||h_errno!=47)return 5;n++;
   }
   p=getprotoent();if(!p||p->p_proto==first)return 6;
 }
 printf("explicit reference-empty calls: %u complete groups; two genuine aliases, independent protocol cursor\n",n);return 0;
}
