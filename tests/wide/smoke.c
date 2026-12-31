#define _GNU_SOURCE
#include <wchar.h>
#include <unistd.h>
#include <stdint.h>
#include <stddef.h>
#include <limits.h>
_Static_assert(sizeof(wchar_t)==4&&WCHAR_MIN==INT_MIN,"signed 32-bit WCHAR");
static uint64_t b[4096],count;static unsigned used;
static void flush(void){size_t n=used*sizeof *b;char*p=(char*)b;while(n){ssize_t k=write(1,p,n);if(k<=0)_exit(22);p+=k;n-=(size_t)k;}used=0;}
static void o(uint64_t x){b[used++]=x;if(used==4096)flush();}
static uint64_t offset(const wchar_t *a,const wchar_t *p){return p?(uint64_t)(p-a):UINT64_MAX;}
static long kern(long no,long a,long b,long c,long d,long e,long f){
 register long r10 __asm__("r10")=d,r8 __asm__("r8")=e,r9 __asm__("r9")=f;
 __asm__ volatile("syscall":"+a"(no):"D"(a),"S"(b),"d"(c),"r"(r10),"r"(r8),"r"(r9):"rcx","r11","memory");return no;
}
static wchar_t *guard(void){
 long p=kern(9,0,12288,0,0x22,-1,0);
 if(p<0||kern(10,p+4096,4096,3,0,0,0))_exit(13);
 return (wchar_t*)(p+8192);
}
static uint32_t rng=324789;
static unsigned rn(unsigned n){rng^=rng<<13;rng^=rng>>17;rng^=rng<<5;return rng%n;}
static const wchar_t val[]={-1,INT_MIN,INT_MAX,1,32,65,97,0xffff,0x10ffff,0x1f4a1,9,0xd800};
static void fill(wchar_t *d,unsigned n){for(unsigned i=0;i<n;i++)d[i]=val[rn(sizeof val/sizeof*val)];d[n]=0;}
static void snapshot(const wchar_t *p,unsigned n){for(unsigned i=0;i<n;i++)o((uint64_t)p[i]);}
int main(void){
 wchar_t *ea=guard(),*ex=guard(),*ed=guard();
 if(wcsncmp(ea,ex,0))return 33;
 count++;
 wchar_t *s=ea-1,*t=ex-1;
 *s=1;*t=2;
 if(wcsncmp(s,t,2)>=0||wcscmp(s,t)>=0||wcscoll(s,t)>=0)return 34;
 count++;
 *s=0;
 if(wcsncmp(s,t,2)>=0||wcsncmp(t,s,2)<=0||wcscmp(t,s)<=0)return 35;
 count++;
 *t=0;
 if(wcsncmp(s,t,SIZE_MAX))return 36;
 count++;
 for(unsigned n=1000;n<=1023;n++){
  wchar_t *a=ea-n-1,*x=ex-n-1;
  for(unsigned i=0;i<n;i++)a[i]=x[i]=INT_MIN;
  a[n]=x[n]=0;
  if(wcslen(a)!=n||wcschr(a,0)!=a+n||wcschr(a,1)||wcscmp(a,x))return 31;
  a[n-1]=1;
  if(wcschr(a,1)!=a+n-1||wcscmp(a,x)<=0||wcscmp(x,a)>=0)return 32;
  count++;
 }
 for(unsigned j=0;j<18000;j++){
  unsigned n=rn(33),m=rn(18);wchar_t *a=ea-n-1,*x=ex-m-1;fill(a,n);fill(x,m);
  if(j%3==0&&m<=n){unsigned k=rn(n-m+1);for(unsigned i=0;i<m;i++)a[k+i]=x[i];}
  if(j%5==0&&m<=n){for(unsigned i=0;i<m;i++)a[i]=x[i];}
  unsigned lim=rn(48);unsigned wide=n+1;
  wchar_t c=j%5?val[rn(sizeof val/sizeof *val)]:0;
  o(wcslen(a));o(wcsnlen(a,lim));o((uint64_t)wcscmp(a,x));o((uint64_t)wcsncmp(a,x,lim));
  o(offset(a,wcschr(a,c)));o(offset(a,wcsrchr(a,c)));o(offset(a,wcsstr(a,x)));o(offset(a,wcswcs(a,x)));count+=8;
  wchar_t *d=ed-wide;
  d[-1]=444444;for(unsigned i=0;i<wide;i++)d[i]=444444;
  o(offset(d,wcscpy(d,a)));snapshot(d-1,wide+1);
  d[-1]=444444;for(unsigned i=0;i<wide;i++)d[i]=444444;
  o(offset(d,wcpcpy(d,a)));snapshot(d-1,wide+1);
  d=ed-lim;
  d[-1]=444444;for(unsigned i=0;i<lim;i++)d[i]=444444;
  o(offset(d,wcsncpy(d,a,lim)));snapshot(d-1,lim+1);
  d[-1]=444444;for(unsigned i=0;i<lim;i++)d[i]=444444;
  o(offset(d,wcpncpy(d,a,lim)));snapshot(d-1,lim+1);count+=4;
  if(lim>0){
   a=ea-lim;x=ex-lim;
   for(unsigned i=0;i<lim;i++){a[i]=1;x[i]=1;}
   o(wcsnlen(a,lim));o((uint64_t)wcsncmp(a,x,lim));
   o(offset(d,wcpncpy(d,a,lim)));snapshot(d-1,lim+1);
   count+=3;
  }
 }
 o(count);flush();return 0;
}
