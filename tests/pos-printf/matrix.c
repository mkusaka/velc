#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <inttypes.h>
#include <stdarg.h>
#include <string.h>
#include <limits.h>
#include <errno.h>
#include <fenv.h>
#include <locale.h>
#include <sys/mman.h>
#include <unistd.h>
_Static_assert(sizeof(long double)==16&&sizeof(void*)==8,"SysV x86-64");
static char *end;
static char *fend;
static unsigned long r=0x49aadc5cf1b991eaUL;
static unsigned rnd(void) {
 r^=r<<13; r^=r>>7; r^=r<<17;
 return (unsigned)(r>>9);
}
static int v(char *dst,size_t cap,const char *fmt,...) {
 va_list ap;
 va_start(ap,fmt);
 int res=vsnprintf(dst,cap,fmt,ap);
 va_end(ap);
 return res;
}
static int twice(char *dst,size_t cap,const char *fmt,...) {
 va_list ap;
 va_start(ap,fmt);
 char b[80]; errno=37;
 int res=vsnprintf(b,sizeof b,fmt,ap);
 int e=errno;
 int rep=vsnprintf(dst,cap,fmt,ap);
 va_end(ap);
 if(res!=rep||e!=errno||(cap&&strncmp(b,dst,cap-1)!=0)){errno=EIO;return -77;}
 return rep;
}
static const char *fmt(const char *s) {
 size_t n=strlen(s);
 char *dst=fend-n-1;
 memcpy(dst,s,n+1);
 return dst;
}
static int malformed(void) {
 const char *bad[]={"unchanged %0$d", "x %1$d %1$f", "x %1$d %d", "x %2$*d", "x %1$d %2$ld %2$d", "x %1$d %1$s"};
 char b[32];
 for(unsigned i=0;i<sizeof bad/sizeof bad[0];i++){
  memset(b,0x5a,sizeof b); errno=0;
  if(v(b,sizeof b,fmt(bad[i]))!=-1||errno!=EINVAL||b[0]||b[1]!=0x5a)return 3;
 }
 return 0;
}
int main(int argc,char **argv) {
 (void)argv;
 char *pages=mmap(0,16384,PROT_READ|PROT_WRITE,MAP_PRIVATE|MAP_ANONYMOUS,-1,0);
 if(pages==MAP_FAILED||mprotect(pages+4096,4096,PROT_NONE)||mprotect(pages+12288,4096,PROT_NONE))return 91;
 end=pages+4096;fend=pages+12288;
 if(argc>1)return malformed();
 char test[32];int reveal=-1;
 if(snprintf(test,sizeof test,"%2$s %1$d %3$n %1$d",12,"x",&reveal)!=8||strcmp(test,"x 12  12")||reveal!=5)return 2;
 char sequential[32]; int count=-1; reveal=-1;
 int nseq=v(sequential,sizeof sequential,"%c/%ls/%d/%.1f/%.1Lf%n!",'x',L"W",-42,1.5,2.5L,&count);
 int npos=v(test,sizeof test,"%1$c/%2$ls/%3$d/%4$.1f/%5$.1Lf%6$n!",'x',L"W",-42,1.5,2.5L,&reveal);
 if(nseq!=16||npos!=nseq||strcmp(sequential,"x/W/-42/1.5/2.5!")||strcmp(test,sequential)||count!=15||reveal!=count)return 6;
 for(int locale=0;locale<2;locale++){
  if(!setlocale(LC_ALL,locale?"C.UTF-8":"C"))return 5;
  for(int i=0;i<64;i++){
   int x=(int)rnd(),y=(int)rnd(),w=(int)(rnd()%36)-18,p=(int)(rnd()%26)-7;
   unsigned z=rnd();
   double d=(double)(rnd()%(1<<20))/128.0, dn=-d;
   const long double lf=(long double)d+0x1p-45L, ln=-lf;
   for(int md=0;md<4;md++)for(int j=0;j<20;j++)for(int k=0;k<5;k++){
    size_t n=(size_t[]){0,1,8,27,112}[k];
    char *b=end-n; if(n)memset(b,0xa5,n); b[-1]=0x7b;
    int c=-7; signed char c8=-7;short c16=-7;long c64=-7;long long cll=-7;
    fesetround((int[]){FE_TONEAREST,FE_DOWNWARD,FE_UPWARD,FE_TOWARDZERO}[md]);
    feclearexcept(FE_ALL_EXCEPT);
    errno=37;
    int (*call)(char*,size_t,const char*,...)=(k%2)?v:snprintf;
    int out=0;
    switch(j){
    case 0:out=call(b,n,fmt("p%3$-9d/%1$+d/%2$#010x/%1$i/q"),x,z,y);break;
    case 1:out=call(b,n,fmt("p%3$*1$.*2$d %2$d %% %1$d"),w,p,x);break;
    case 2:out=call(b,n,fmt("p%3$*1$.*2$s/%4$c"),w,p,"héllø $",95);break;
    case 3:out=call(b,n,fmt("p%3$*1$.*2$a/%3$g/%4$E"),w,p,d,dn);break;
    case 4:out=call(b,n,fmt("p%3$*1$.*2$La %3$.18Lg / %4$.14Lf"),w,p,lf,ln);break;
    case 5:out=call(b,n,fmt("p%2$hhd %1$hu %3$jd %4$td %5$#zx %6$llu"),x,y,(intmax_t)UINT_MAX*x,(ptrdiff_t)y,(size_t)z,ULLONG_MAX);break;
    case 6:out=call(b,n,fmt("p%9$c %8$d %7$d %6$d %5$d %4$d %3$d %2$d %1$d"),x,y,3,4,5,6,7,8,79);break;
    case 7:out=call(b,n,fmt("p%9$.1f %8$.1f %7$.1f %6$.1f %5$.1f %4$.1f %3$.1f %2$.1f %1$.1f"),d,dn,3.,4.,5.,6.,7.,8.,9.5);break;
    case 8:out=call(b,n,fmt("p%9$s %8$La %7$a %6$i %5$i %4$i %3$i %2$i %1$i"),x,y,3,4,5,6,d,lf,"spill");break;
    case 9:out=call(b,n,fmt("p%1$*1$d %1$c"),w);break;
    case 10:out=call(b,n,fmt("p%2$n %1$'d %2$n"),x,&c);break;
    case 11:out=call(b,n,fmt("p%2$hhn %3$hn %4$ln %5$lln %1$d"),x,&c8,&c16,&c64,&cll);break;
    case 12:out=call(b,n,fmt("p%1$p %2$20p %3$s"),(void*)(uintptr_t)z,(void*)0,(char*)0);break;
    case 13:out=call(b,n,fmt("p%*2$m %1$d %1$'d"),x,w);break;
    case 14:out=call(b,n,fmt("prefix %2$d"),x,y);break;
    case 15:out=call(b,n,fmt("prefix %10$d"),x);break;
    case 16:out=call(b,n,fmt("prefix %1$2147483648d"),x);break;
    case 17:out=call(b,n,fmt("prefix %1$*2$d"),x,INT_MAX);break;
    case 18:out=call(b,n,fmt("prefix %1$.2147483648d"),x);break;
    case 19:out=twice(b,n,fmt("%2$d/%1$.1Lf"),lf,13);break;
    }
    int e=errno,fl=fetestexcept(FE_ALL_EXCEPT);
    printf("%d %d %d %d %d %d %d %d %d %d %d %ld %lld %d ",locale,i,md,j,k,out,e,fl,c,(int)c8,(int)c16,c64,cll,b[-1]);
    for(size_t t=0;t<n;t++)printf("%02x",(unsigned char)b[t]);
    puts("");
   }
  }
 }
 return 0;
}
