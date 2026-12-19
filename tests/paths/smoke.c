#define _GNU_SOURCE
#include <unistd.h>
#include <stdlib.h>
#include <stdint.h>
#include <stddef.h>
#include <errno.h>
#include <string.h>
#include <libgen.h>
extern char *__xpg_basename(char *);
extern void *__real_malloc(size_t);
static volatile int fail;
void *__wrap_malloc(size_t n){
 if(fail){fail=0;errno=ENOMEM;return NULL;}
 return __real_malloc(n);
}
static uint64_t out[4096],count;
static unsigned used;
static void flush(void){
 size_t left=used*sizeof(*out);char *p=(char*)out;
 while(left){ssize_t n=write(1,p,left);if(n<=0)_exit(17);left-=(size_t)n;p+=n;}
 used=0;
}
static void emit(uint64_t x){out[used++]=x;if(used==4096)flush();}
static void string(const unsigned char *s){while(*s)emit(*s++);emit(0);}
static char *(*path[3])(char*)={basename,dirname,__xpg_basename};
static void paths(const char *s){
 unsigned n=0;while(s&&s[n])n++;
 for(int j=0;j<3;j++){
  unsigned char p[132];for(unsigned i=0;i<sizeof p;i++)p[i]=0xa5;
  if(s)for(unsigned i=0;i<=n;i++)p[i]=(unsigned char)s[i];
  char *r=path[j](s?(char*)p:NULL);
  uintptr_t addr=(uintptr_t)r,base=(uintptr_t)p;
  emit(addr>=base&&addr<=base+n?addr-base:UINT64_MAX);
  string((unsigned char*)r);
  for(unsigned i=0;i<sizeof p;i++)emit(p[i]);
  count++;
 }
}
static long kernel(long no,long a,long b,long c,long d,long e,long f){
 register long r10 __asm__("r10")=d,r8 __asm__("r8")=e,r9 __asm__("r9")=f;
 __asm__ volatile("syscall":"+a"(no):"D"(a),"S"(b),"d"(c),"r"(r10),"r"(r8),"r"(r9):"rcx","r11","memory");return no;
}
static unsigned char *guard(void){
 long p=kernel(9,0,12288,0,0x22,-1,0);
 if(p<0||kernel(10,p+4096,4096,3,0,0,0))_exit(18);
 return (unsigned char*)(p+8192);
}
static void duplicated(char *p,size_t n,int bounded,int failure){
 errno=181;fail=failure;
 unsigned char *v=(unsigned char*)(bounded?strndup(p,n):strdup(p));
 int e=errno;
 if(fail)_exit(19);
 if(failure){if(v||e!=ENOMEM)_exit(20);emit((uint64_t)e);}
 else {if(!v||v==(unsigned char*)p||e!=181)_exit(21);string(v);free(v);}
 count++;
}
static uint32_t state=54183;
static unsigned r(void){state^=state<<13;state^=state>>17;state^=state<<5;return state;}
int main(void){
 static const char *fixed[]={NULL,"","/","//","///",".","..","./","../","foo","foo/","/foo//","foo/bar","/a/","a///","//a","//a//b/","///x////."};
 for(unsigned i=0;i<sizeof fixed/sizeof(*fixed);i++)paths(fixed[i]);
 for(unsigned i=0;i<5000;i++){
  char pathbuf[130];unsigned n=r()%129;
  for(unsigned j=0;j<n;j++)pathbuf[j]="/aa///..bbXY"[r()%12];
  pathbuf[n]=0;paths(pathbuf);
 }
 unsigned char *end=guard();
 for(unsigned n=0;n<128;n++){
  unsigned char *s=end-n-1;for(unsigned j=0;j<n;j++)s[j]=(unsigned char)(1+(j*73u)%255);s[n]=0;
  duplicated((char*)s,n,0,0);duplicated((char*)s,n,0,1);
  for(unsigned lim=0;lim<n+2;lim++){
   duplicated((char*)s,lim,1,0);
   if(lim==n)duplicated((char*)s,lim,1,1);
  }
  for(unsigned j=0;j<n;j++)if(s[j]!=(unsigned char)(1+(j*73u)%255))return 25;
  if(s[n]!=0)return 26;
  if(n){
   unsigned char *y=end-n;for(unsigned j=0;j<n;j++)y[j]=(unsigned char)(1+(j*73u)%255);
   duplicated((char*)y,n,1,0);duplicated((char*)y,n,1,1);
  }
 }
 emit(count);flush();return 0;
}
