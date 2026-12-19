#define _GNU_SOURCE
#include <stdint.h>
#include <unistd.h>
#include <shadow.h>
#include <errno.h>
struct S{uint16_t c;uint8_t t,f;uint32_t k;};
struct P{unsigned short n;struct S*p;};
static int guard(void){
 struct S f[]={{0x20,0,0,4},{0x15,1,0,0xc000003e},{0x06,0,0,0x30000},{0x20,0,0,0},
 {0x15,3,0,1},{0x15,2,0,60},{0x15,1,0,231},{0x06,0,0,0x30000},{0x06,0,0,0x7fff0000}};
 struct P p={sizeof f/sizeof *f,f};
 return syscall(157L,38L,1L,0L,0L,0L)==0&&syscall(317L,1L,0L,&p)==0;
}
int main(void){
 if(!guard())return 77;
 for(int i=-256;i<=256;i++){
   errno=i;
   if(gethostid()!=0||errno!=i)return 1;
   if(lckpwdf()!=0||errno!=i)return 2;
   setspent();if(errno!=i)return 3;
   if(getspent()||errno!=i)return 4;
   endspent();if(errno!=i)return 5;
   if(ulckpwdf()!=0||errno!=i)return 6;
 }
 static const char s[]="513 reference-only rows: zero/null/no operation, no errno writes\n";
 return write(1,s,sizeof s-1)==(ssize_t)(sizeof s-1)?0:7;
}
