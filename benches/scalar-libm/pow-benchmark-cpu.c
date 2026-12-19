#define _GNU_SOURCE
#include <dlfcn.h>
#include <stdint.h>
#include <inttypes.h>
#include <stdio.h>
#include <stdlib.h>
#include <sys/stat.h>
#include <time.h>
typedef union{uint64_t u;double x;} B;
enum { SIZE=2048, REPEAT=128 };
static B x[SIZE],y[SIZE];
typedef double(*F)(double);typedef double(*F2)(double,double);
static uint64_t ns(void){struct timespec s;if(clock_gettime(CLOCK_THREAD_CPUTIME_ID,&s))exit(91);return 1000000000ULL*s.tv_sec+s.tv_nsec;}
static uint64_t next(uint64_t *s){uint64_t v=*s;v^=v<<13;v^=v>>7;v^=v<<17;return *s=v;}
static int owner(void *p,const char *name){Dl_info di;struct stat a,b;return p&&dladdr(p,&di)&&!stat(name,&a)&&!stat(di.dli_fname,&b)&&a.st_dev==b.st_dev&&a.st_ino==b.st_ino;}
int main(int argc,char**argv){
 if(argc!=3)return 64;
 void*h=dlopen(argv[1],RTLD_NOW|RTLD_LOCAL);if(!h)return 65;
 static const char*n[]={"atan2","cos","exp","log","pow","sin"};void *f[6];
 for(int i=4;i<5;i++)if(!owner(f[i]=dlsym(h,n[i]),argv[2]))return 66;
 for(int k=4;k<5;k++)for(int c=0;c<6;c++){
   uint64_t s=UINT64_C(0x315dd64817ab61);
   for(int j=0;j<SIZE;j++){
     uint64_t p=next(&s),q=next(&s);B a={.u=UINT64_C(0x3ff0000000000000)|(p&UINT64_C(0x000fffffffffffff))},b={.u=UINT64_C(0x3ff0000000000000)|(q&UINT64_C(0x000fffffffffffff))};
     x[j].x=(a.x-1.5)*8.0;y[j].x=(b.x-1.5)*8.0;
     if(k==3||k==4)x[j].x=a.x;
     if(c){switch(k){
      case 0: x[j].u=(x[j].u&UINT64_C(0x800fffffffffffff))|((uint64_t)(510+(p>>54))<<52);
              y[j].u=(y[j].u&UINT64_C(0x800fffffffffffff))|((uint64_t)(510+(q>>54))<<52);break;
      case 1: case 5:x[j].u=(x[j].u&UINT64_C(0x800fffffffffffff))|((uint64_t)(1120+((q>>54)%900))<<52);break;
      case 2:x[j].x=(a.x-1.5)*1320.0;break;
      case 3:x[j].u=(a.u&UINT64_C(0x000fffffffffffff))|((uint64_t)(1+((q>>52)%2045))<<52);break;
      case 4:
            if(c==1){x[j].x=0.5+a.x*0.5;y[j].x=(b.x-1.5)*500.0;}
            else if(c==2){x[j].x=-a.x;y[j].x=(double)((int)(q%257)-128);}
            else if(c==3){x[j].u=(a.u&UINT64_C(0x000fffffffffffff))|((1+(p%2046))<<52);y[j].x=(b.x-1.5)*4;}
            else if(c==4){x[j].x=a.x;y[j].u=(q&UINT64_C(0x800fffffffffffff))|((q%4==0 ? 1023u : q%4==1 ? 905u : q%4==2 ? 1100u : 1024u)*UINT64_C(0x0010000000000000));}
            else {x[j].x=q%4==0 ? 1.0 : q%4==1 ? -0.0 : q%4==2 ? -a.x : a.x; y[j].x=q%4==3 ? (b.x-1.5)*16 : (double)((int)(p%257)-128);}
            break;
     }}
   }
   uint64_t z=0,start=ns(); if(k==0||k==4){F2 fn=(F2)f[k];for(int it=0;it<REPEAT;it++)for(int j=0;j<SIZE;j++){B r={.x=fn(x[j].x,y[j].x)};z+=r.u;}}
   else{F fn=(F)f[k];for(int it=0;it<REPEAT;it++)for(int j=0;j<SIZE;j++){B r={.x=fn(x[j].x)};z+=r.u;}}
   printf("%s,%d,%u,%"PRIu64",%016"PRIx64"\n",n[k],c,SIZE*REPEAT,ns()-start,z);
 }
}
