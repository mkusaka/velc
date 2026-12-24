#define _GNU_SOURCE
#include <inttypes.h>
#include <stdint.h>
#include <stdlib.h>
#include <limits.h>
#include <strings.h>
#include <unistd.h>
_Static_assert(sizeof(div_t)==8 && sizeof(ldiv_t)==16 && sizeof(lldiv_t)==16 && sizeof(imaxdiv_t)==16,"SysV LP64 C return objects");
static uint64_t record[4096];
static unsigned used;
static uint64_t tests;
static void flush(void){
 size_t left=used*sizeof(*record);char *p=(char*)record;
 while(left){ssize_t n=write(1,p,left);if(n<=0)_exit(12);left-=(size_t)n;p+=n;}
 used=0;
}
static void emit(uint64_t x){record[used++]=x;if(used==4096)flush();}
static void binary(int64_t n,int64_t d){
 if(n!=INT64_MIN){emit((uint64_t)labs(n));emit((uint64_t)llabs(n));emit((uint64_t)imaxabs(n));tests+=3;}
 emit((uint64_t)ffsl(n));emit((uint64_t)ffsll(n));tests+=2;
 if(d&&!(n==INT64_MIN&&d==-1)){
  ldiv_t a=ldiv(n,d);lldiv_t b=lldiv(n,d);imaxdiv_t c=imaxdiv(n,d);
  emit((uint64_t)a.quot);emit((uint64_t)a.rem);emit((uint64_t)b.quot);emit((uint64_t)b.rem);
  emit((uint64_t)c.quot);emit((uint64_t)c.rem);tests+=3;
 }
 int n32=(int)n,d32=(int)d;
 if(n32!=INT_MIN){emit((uint64_t)abs(n32));tests++;}
 emit((uint64_t)ffs(n32));tests++;
 if(d32&&!(n32==INT_MIN&&d32==-1)){
  div_t a=div(n32,d32);emit((uint64_t)a.quot);emit((uint64_t)a.rem);tests++;
 }
}
static uint64_t rng=UINT64_C(0x9d4817a5c53e1849);
static uint64_t random64(void){rng^=rng<<13;rng^=rng>>7;rng^=rng<<17;return rng;}
static long kernel(long no,long a,long b,long c,long d,long e,long f) {
 register long r10 __asm__("r10")=d,r8 __asm__("r8")=e,r9 __asm__("r9")=f;
 __asm__ volatile("syscall":"+a"(no):"D"(a),"S"(b),"d"(c),"r"(r10),"r"(r8),"r"(r9):"rcx","r11","memory");
 return no;
}
static unsigned char *guarded(void){
 long m=kernel(9,0,12288,0,0x22,-1,0);
 if(m<0||kernel(10,m+4096,4096,3,0,0,0))_exit(13);
 return (unsigned char*)(m+4096);
}
int main(void){
 int64_t e[]={INT64_MIN,INT64_MIN+1,INT_MIN,INT_MIN+1,-127,-2,-1,0,1,2,127,INT_MAX,INT64_MAX-1,INT64_MAX};
 unsigned count=sizeof e/sizeof *e;
 for(unsigned a=0;a<count;a++)for(unsigned b=0;b<count;b++)binary(e[a],e[b]);
 for(unsigned a=0;a<64;a++){uint64_t n=UINT64_C(1)<<a;binary((int64_t)n,29);binary((int64_t)(0-n),-29);}
 for(unsigned a=0;a<65536;a++){
  int64_t n=(int64_t)random64();int64_t d=(int64_t)random64();
  if(a&1)d=(d>>48);
  if(a&2)n=(n>>48);
  binary(n,d);
 }
 unsigned char *src=guarded(),*dst=guarded();
 for(int ns=-16;ns<=130;ns++){
  unsigned bytes=ns<=0?0:(unsigned)ns;
  for(unsigned side=0;side<4;side++){
   unsigned char *a=(side&1)?src+4096-bytes:src;
   unsigned char *b=(side&2)?dst+4096-bytes:dst;
   for(unsigned i=0;i<4096;i++){src[i]=(unsigned char)(i*73+15);dst[i]=0xA5;}
   swab(a,b,ns);tests++;
   for(unsigned i=0;i<4096;i++)emit(dst[i]);
  }
 }
 emit(tests);flush();return 0;
}
