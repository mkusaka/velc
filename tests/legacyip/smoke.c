#define _GNU_SOURCE
#include <arpa/inet.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <errno.h>
static uint64_t h=0xcbf29ce484222325ULL;
static unsigned long long obs;
static void add(uint32_t v) { h=(h^v)*1099511628211ULL; obs++; }
static int parse(const char*s) {
 struct {unsigned char pre[4];struct in_addr a;unsigned char post[4];} x;
 memset(&x,0xa5,sizeof x);
 errno=77;int ok=inet_aton(s,&x.a);add(ok);add(x.a.s_addr);add(errno);
 if(memcmp(x.pre,"\245\245\245\245",4)||memcmp(x.post,"\245\245\245\245",4)) return 1;
 errno=77;uint32_t a=inet_addr(s);add(a);add(errno);errno=77;uint32_t n=inet_network(s);add(n);add(errno);
 if(a!=(ok?x.a.s_addr:UINT32_MAX)||n!=ntohl(a)) return 2;
 return 0;
}
int main(void){
 const char* bad[]={"","+1"," 1","-1","1z","1.","1..2",".1","0xffffffff","0x100000000","1.0xffffff","1.0x1000000","1.2.0xffff","1.2.0x10000","1.2.3.0x100","2.256.0.0","1.2.3.4.5","00009","0x","18446744073709551616","18446744073709551616 ", "184467440737095516160.1"};
 for(unsigned i=0;i<sizeof bad/sizeof bad[0];i++) if(parse(bad[i])) return 3;
 char *prev=0,text[96],strict[16]; uint32_t z=1;
 for(unsigned i=0;i<24000;i++){
   z=z*1664525u+1013904223u;
   for(int n=1;n<=4;n++){
     switch(n){case 1:snprintf(text,sizeof text,"0x%x",z);break;
       case 2:snprintf(text,sizeof text,"%o.0x%x",(z>>24)&511,z&0x1ffffff); break;
       case 3:snprintf(text,sizeof text,"0%o.%u.%u",z>>24,(z>>16)&511,z&0x1ffff);break;
       default:snprintf(text,sizeof text,"%u.0%o.0x%x.%u",z>>24,(z>>16)&511,(z>>8)&511,z&511);}
     if(parse(text))return 4;
   }
   struct in_addr a={z};const void *p=inet_ntop(AF_INET,&a,strict,sizeof strict); char *b=inet_ntoa(a);
   if(!p||!b||strcmp(strict,b)||(prev&&prev!=b))return 5;
   prev=b; for(const char*s=b;*s;s++) add((unsigned char)*s);
   add(inet_lnaof(a));add(inet_netof(a));
   add(inet_makeaddr((i%3==0)?(z>>24):(i%3==1)?(z>>16):z,~z).s_addr);
 }
 printf("legacy-ipv4 %llu %016llx\n",obs,(unsigned long long)h);return 0;
}
