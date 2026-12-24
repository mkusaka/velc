#include <errno.h>
#include <locale.h>
#include <stdio.h>
#include <stdlib.h>
#include <stdarg.h>
#include <string.h>
#include <wchar.h>
#include <stdint.h>
#include <sys/mman.h>
#include <unistd.h>
_Static_assert(sizeof(wchar_t)==4&&sizeof(wint_t)==4,"SysV wide types");
static int v(char *dst,size_t cap,const char *f,...) {
 va_list ap; va_start(ap,f); int r=vsnprintf(dst,cap,f,ap); va_end(ap); return r;
}
static uint32_t seed=0xa91d2991U;
static uint32_t rnd(void) {
 seed^=seed<<13; seed^=seed>>17; seed^=seed<<5; return seed;
}
static void hex(const char *s,size_t n) {
 for(size_t i=0;i<n;i++)printf("%02x",(unsigned char)s[i]);
 puts("");
}
static const uint32_t boundaries[]={
 0,1,0x41,0x7e,0x7f,0x80,0x9f,0xff,0x100,0x7ff,0x800,0xd7ff,0xd800,
 0xdfff,0xdf7f,0xdf80,0xdffe,0xdfff,0xe000,0xfffe,0xffff,0x10000,0x1f600,
 0x10fffe,0x10ffff,0x110000,0x7fffffff,0x80000000U,0xffffffffU
};
static int via_file(int locale) {
 static const wchar_t w[]={ 'x',0x41,0x1f600,0 };
 char *s=0; size_t n=0;
 FILE *f=open_memstream(&s,&n);
 if(!f)return 11;
 errno=37; int rc=fprintf(f,"prefix:%1$-12ls;%2$lc!",w,(wint_t)'@');
 int err=errno;
 if(fclose(f))return 12;
 printf("%d mem %d %d %zu ",locale,rc,err,n); hex(s,n); free(s);
 int p[2];if(pipe(p))return 13;
 errno=37; rc=dprintf(p[1],"prefix:%-12ls;%lc!",w,(wint_t)'@');err=errno;
 if(close(p[1]))return 14;
 char buf[64];
 ssize_t rd=read(p[0],buf,sizeof buf);
 if(rd<0||read(p[0],buf+rd,1)!=0||close(p[0]))return 15;
 printf("%d fd %d %d %zd ",locale,rc,err,rd); hex(buf,(size_t)rd);
 return 0;
}
int main(void) {
 char *pages=mmap(0,24576,PROT_READ|PROT_WRITE,MAP_PRIVATE|MAP_ANONYMOUS,-1,0);
 if(pages==MAP_FAILED||mprotect(pages+4096,4096,PROT_NONE)||mprotect(pages+12288,4096,PROT_NONE)
  ||mprotect(pages+20480,4096,PROT_NONE))return 91;
 char *end=pages+4096, *fend=pages+20480;
 wchar_t *wend=(wchar_t *)(pages+12288);
 const char *fs[]={"pre<%lc>post","pre<%*lc>post","pre<%2$*1$lc>post","pre<%C>post","pre<%ls>post",
   "pre<%*.*ls>post","pre<%3$*1$.*2$ls>post","pre<%S>post","pre<%2$ls/%1$lc>post"};
 for(int locale=0;locale<2;locale++){
  if(!setlocale(LC_ALL,locale?"C.UTF-8":"C"))return 2;
  for(int i=0;i<120;i++){
   const unsigned j=(unsigned)i;
   uint32_t raw=j<sizeof boundaries/sizeof boundaries[0]?boundaries[j]:rnd()%0x120000;
   int width=(int)(rnd()%29)-14, prec=(int)(rnd()%22)-4;
   wchar_t *w=wend-6;
   w[0]=(wchar_t)(i%4==0?'A':raw); w[1]=L'X'; w[2]=(wchar_t)raw;
   w[3]=(wchar_t)(i%3?'!':0xdfff); w[4]=(wchar_t)(i%5?0x1f600:0xdf81); w[5]=0;
   for(int t=0;t<9;t++)for(int k=0;k<5;k++){
    size_t n=(size_t[]){0,1,8,18,89}[k];
    char *b=end-n; if(n)memset(b,0xa5,n); b[-1]=0x7a;
    const char *f=fs[t]; size_t z=strlen(f); char *format=fend-z-1; memcpy(format,f,z+1);
    int (*call)(char*,size_t,const char*,...)=(k%2)?v:snprintf;
    errno=37; int rc=0;
    switch(t){
      case 0:case 3:rc=call(b,n,format,(wint_t)raw);break;
      case 1:case 2:rc=call(b,n,format,width,(wint_t)raw);break;
      case 4:case 7:rc=call(b,n,format,w);break;
      case 5:case 6:rc=call(b,n,format,width,prec,w);break;
      case 8:rc=call(b,n,format,(wint_t)raw,w);break;
    }
    int err=errno;
    printf("%d %d %d %d %d %d %d ",locale,i,t,k,rc,err,(int)b[-1]);hex(b,n);
   }
  }
  for(int i=0;i<4;i++){
   wchar_t *w=wend-1;
   *w=(wchar_t)(locale?0x1f600:0xdf81);
   size_t n=80; char *b=end-n; memset(b,0x5a,n);
   // No NUL wchar: the requested precision is exactly the encoding
   // length or smaller. Reading the next wchar faults in the guard page.
   const char *format=i%2?"<%2$.*1$ls>":"<%.*ls>";
   int precis=(i/2)?(locale?4:1):(locale?3:0);
   errno=37;int rc=snprintf(b,n,format,precis,w);int err=errno;
   printf("%d page %d %d %d ",locale,i,rc,err);hex(b,n);
  }
  char zeroes[3]={'!','!','!'};
  int count=-1;
  if(snprintf(zeroes,sizeof zeroes,"%1$lc%2$n",(wint_t)0,&count)!=1||
     count!=1||zeroes[0]!=0||zeroes[1]!=0||zeroes[2]!='!')return 6;
  int r=via_file(locale);if(r)return r;
 }
 return 0;
}
