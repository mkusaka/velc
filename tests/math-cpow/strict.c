#include <complex.h>
#include <errno.h>
#include <stdint.h>
#include <stdio.h>
typedef union{double _Complex c;uint64_t u[2];} Z64;
typedef union{float _Complex c;uint32_t u[2];} Z32;
typedef struct{uint64_t r,i;uint32_t mx;uint16_t sw,cw,en,zero;uint32_t pad;} Row;
_Static_assert(sizeof(Row)==32,"padding-free rows");
static uint64_t next(uint64_t*s){uint64_t x=*s;x^=x<<13;x^=x>>7;x^=x<<17;return *s=x;}
int main(void){
 uint64_t seed=0x9525aa6ebae71a3b;Row row[1024];unsigned k=0;
#ifdef ORACLE
 (void)row;(void)k;
#endif
 const uint64_t edge64[]={0,1,0x000fffffffffffffull,0x0010000000000000ull,0x3ff0000000000000ull,
      0x7fda827999fcef32ull,0x7fefffffffffffffull,0x7ff0000000000000ull,0x7ff0000000000001ull,0x7ff8000000000001ull};
 const uint32_t edge32[]={0,1,0x007fffffu,0x00800000u,0x3f800000u,0x7f7fffffu,0x7f800000u,0x7f800001u,0x7fc00001u};
 for(unsigned rc=0;rc<4;rc++)for(unsigned width=0;width<2;width++)for(unsigned j=0;j<90000;j++){
   uint64_t u=next(&seed),v=next(&seed),a,b,c,d,r,i;
   unsigned cw=0x37f|((3-rc)<<10),mx=0x1f80|(rc<<13)|(j%9==0?0x3f:0);
#ifndef ORACLE
   if(j%41==0)mx|=0x8000;
   if(j%43==0)mx|=0x0040;
#endif
   _Alignas(16) unsigned state[7]={cw,j%7==0?0x3f:0,0xffff,0,0,0,0};
   unsigned short sw,outcw;unsigned outmx;
   if(width==0){
     Z64 z={.u={u,v}},y;
     if(j%3==0)z.u[0]=(u&0x8000000000000000ull)|((edge64[(u>>48)%10]+((j/3)%5)-2)&0x7fffffffffffffffull);
     if(j%5==0)z.u[1]=(v&0x8000000000000000ull)|((edge64[(v>>48)%10]+((j/5)%5)-2)&0x7fffffffffffffffull);
     if(j%11==0)z.u[1]=(v&0x800fffffffffffffull)|(z.u[0]&0x7ff0000000000000ull);
     Z64 w={.u={next(&seed),next(&seed)}};
     if(j%3==0)w.u[0]=edge64[(u>>43)%10]|(u&0x8000000000000000ull);
     if(j%7==0)w.u[1]=edge64[(v>>43)%10]|(v&0x8000000000000000ull);
     if(j%13==0){union{double f;uint64_t u;} q={.f=((int)(u%2048)-1024)*0x1p-6};w.u[0]=q.u;q.f=((int)(v%2048)-1024)*0x1p-6;w.u[1]=q.u;}
     if(j%17==0){union{double f;uint64_t u;} q={.f=((int)(u%4096)-2048)*0x1p-9};z.u[0]=q.u;q.f=((int)(v%4096)-2048)*0x1p-9;z.u[1]=q.u;}
     if(j%19==0){union{double f;uint64_t u;} t;
       t.f=((int)(u%4096)-2048)*0x1p-9;z.u[0]=t.u;
       t.f=((int)(v%4096)-2048)*0x1p-9;z.u[1]=t.u;
       t.f=((int)(next(&seed)%2048)-1024)*0x1p-6;w.u[0]=t.u;
       t.f=((int)(next(&seed)%2048)-1024)*0x1p-6;w.u[1]=t.u;
     }
     c=w.u[0];d=w.u[1];
     a=z.u[0];b=z.u[1];
     __asm__ volatile("fldenv %0;ldmxcsr %1"::"m"(state),"m"(mx):"memory");
     errno=183;y.c=cpow(z.c,w.c);r=y.u[0];i=y.u[1];
   }else{
     Z32 z={.u={(uint32_t)u,(uint32_t)v}},y;
     if(j%3==0)z.u[0]=((uint32_t)u&0x80000000u)|((edge32[(u>>48)%9]+((j/3)%5)-2)&0x7fffffffu);
     if(j%5==0)z.u[1]=((uint32_t)v&0x80000000u)|((edge32[(v>>48)%9]+((j/5)%5)-2)&0x7fffffffu);
     if(j%11==0)z.u[1]=((uint32_t)v&0x807fffffu)|(z.u[0]&0x7f800000u);
     Z32 w={.u={(uint32_t)next(&seed),(uint32_t)next(&seed)}};
     if(j%3==0)w.u[0]=edge32[(u>>43)%9]|((uint32_t)u&0x80000000u);
     if(j%7==0)w.u[1]=edge32[(v>>43)%9]|((uint32_t)v&0x80000000u);
     if(j%13==0){union{float f;uint32_t u;} q={.f=((int)(u%2048)-1024)*0x1p-6f};w.u[0]=q.u;q.f=((int)(v%2048)-1024)*0x1p-6f;w.u[1]=q.u;}
     if(j%17==0){union{float f;uint32_t u;} q={.f=((int)(u%4096)-2048)*0x1p-9f};z.u[0]=q.u;q.f=((int)(v%4096)-2048)*0x1p-9f;z.u[1]=q.u;}
     if(j%19==0){union{float f;uint32_t u;} t;
       t.f=((int)(u%4096)-2048)*0x1p-9;z.u[0]=t.u;
       t.f=((int)(v%4096)-2048)*0x1p-9;z.u[1]=t.u;
       t.f=((int)(next(&seed)%2048)-1024)*0x1p-6;w.u[0]=t.u;
       t.f=((int)(next(&seed)%2048)-1024)*0x1p-6;w.u[1]=t.u;
     }
     c=w.u[0];d=w.u[1];
     a=z.u[0];b=z.u[1];
     __asm__ volatile("fldenv %0;ldmxcsr %1"::"m"(state),"m"(mx):"memory");
     errno=183;y.c=cpowf(z.c,w.c);r=y.u[0];i=y.u[1];
   }
   __asm__ volatile("fnstsw %0;fnstcw %1;stmxcsr %2":"=m"(sw),"=m"(outcw),"=m"(outmx)::"memory");
#ifdef ORACLE
   if(j%41==0||(j%19==0&&j%5==0))printf("%u %u %016llx %016llx %016llx %016llx %016llx %016llx\n",width,rc,(unsigned long long)a,(unsigned long long)b,(unsigned long long)c,(unsigned long long)d,(unsigned long long)r,(unsigned long long)i);
#else
   (void)a;(void)b;(void)c;(void)d;
   row[k++]=(Row){r,i,outmx,(uint16_t)(sw&0x3f),outcw,(uint16_t)errno,0,0};
   if(k==1024){if(fwrite(row,sizeof*row,k,stdout)!=k)return 2;k=0;}
#endif
 }
#ifdef ORACLE
 return 0;
#else
 return k&&fwrite(row,sizeof*row,k,stdout)!=k;
#endif
}
