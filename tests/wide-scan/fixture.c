#define _GNU_SOURCE
#include <errno.h>
#include <inttypes.h>
#include <locale.h>
#include <stdarg.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>
#include <wchar.h>

static int swv(const wchar_t *s, const wchar_t *fmt, ...) {
  va_list ap;
  va_start(ap, fmt);
  int n = vswscanf(s, fmt, ap);
  va_end(ap);
  return n;
}
static int fwv(FILE *f, const wchar_t *fmt, ...) {
  va_list ap;
  va_start(ap, fmt);
  int n = vfwscanf(f, fmt, ap);
  va_end(ap);
  return n;
}
static int wv(const wchar_t *fmt, ...) {
  va_list ap;
  va_start(ap, fmt);
  int n = vwscanf(fmt, ap);
  va_end(ap);
  return n;
}
static FILE *local_file(const char *s, int nonseek) {
  int p[2];
  FILE *f;
  if (nonseek) {
    if (pipe(p)) exit(2);
    if (write(p[1],s,strlen(s)) != (ssize_t)strlen(s)) exit(2);
    if (close(p[1])) exit(2);
    if (!(f=fdopen(p[0],"r"))) exit(2);
  } else {
    if (!(f=tmpfile())) exit(2);
    int fd=fileno(f);
    if(write(fd,s,strlen(s)) != (ssize_t)strlen(s) || lseek(fd,0,SEEK_SET)) exit(2);
  }
  return f;
}
static uint64_t bits(double f) {uint64_t u; memcpy(&u,&f,sizeof u); return u;}
int main(void) {
  static const struct { const char *ascii; } cases[] = {
    {"42x"}, {"-0x12 "}, {"  +99 "}, {"201"}, {"011,"}, {"0x."},
    {"  -  "}, {"0xx"}, {"-2147483649 "}, {"79999"}, {"inf "}, {"NAN!"}, {"-INF+"},
    {"0x.1p4 "}, {"5e-323 "}, {"6.25e+4 "}, {"0x1p !"}, {"1e+x"}, {"x"}, {""}
  };
  const wchar_t *fmts[]={ L" %i%n",L" %x%n",L" %3d%n",L" %10lf%n",L" %*3d%n" };
  for(int locale=0; locale<2; ++locale) {
    if (!setlocale(LC_ALL,locale?"C.UTF-8":"C")) return 2;
    for (unsigned i=0;i<sizeof cases/sizeof *cases;++i)
      for (unsigned w=0;w<sizeof fmts/sizeof *fmts;++w)
        for(int pipe=0;pipe<2;++pipe) {
          FILE *f=local_file(cases[i].ascii,pipe);
          int n=-9, v=31337, r;
          unsigned x=31337;
          double d=-0.25;
          errno=97;
          if(w==3)r=fwv(f,fmts[w],&d,&n);
          else if(w==4)r=fwv(f,fmts[w],&n);
          else if(w==1)r=fwv(f,fmts[w],&x,&n);
          else r=fwv(f,fmts[w],&v,&n);
          int e=errno, eof=feof(f), err=ferror(f);
          long pos=pipe?-1:ftell(f);
          wint_t c=fgetwc(f);
          printf("n %d %u %u %d %d %d %u %" PRIx64 " %d %d %d %ld %x\n",
                 locale,i,w,pipe,r,v,x,bits(d),e,eof,err,pos,c);
          if(fclose(f))return 2;
        }
    wchar_t a[12]={0},b[12]={0};
    unsigned char s[24]={0};
    int n=-9, m=-9, v=-9;
    const wchar_t *input=locale?L"βγ 7 alpha!":L"BC 7 alpha!";
    int r=swv(input,L"%2ls%n %d %5[a-z]%n",a,&n,&v,s,&m);
    printf("string %d %d %x %x %d %d %s %d\n",locale,r,(unsigned)a[0],(unsigned)a[1],n,v,s,m);
    n=-9;v=-9;
    r=swscanf(L"ABCDEFGHI",L"%3lc%n",b,&n);
    printf("wide %d %d %x %x %x %d\n",locale,r,(unsigned)b[0],(unsigned)b[1],(unsigned)b[2],n);
    int x=-2,y=-3;
    r=swscanf(L"17 9",L"%2$d %1$d",&x,&y);
    printf("pos %d %d %d %d\n",locale,r,x,y);
    r=swscanf(L"",L"%d",&v);
    printf("eof %d %d\n",locale,r);
    FILE *f=local_file(locale?"[αβ]XYZ":"[AB]XYZ",1);
    r=fwscanf(f,L"%10l[^]]%3l[].]",a,b);
    wint_t c=fgetwc(f);
    printf("set %d %d %x %x %x %x %x\n",locale,r,(unsigned)a[0],(unsigned)a[1],(unsigned)a[2],(unsigned)b[0],c);
    if(fclose(f))return 2;
  }
  int fds[2];
  if(pipe(fds)||write(fds[1],"10 20",5)!=5||close(fds[1])||dup2(fds[0],0)!=0||close(fds[0]))return 2;
  int x=-1,y=-1;
  int r=wscanf(L"%d",&x);
  int t=wv(L"%d",&y);
  printf("stdin %d %d %d %d\n",r,t,x,y);
  return 0;
}
