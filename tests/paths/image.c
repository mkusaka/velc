#define _GNU_SOURCE
#include <errno.h>
#include <libgen.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
extern char *__xpg_basename(char *);
static unsigned rows;
static void require(int ok) { if (!ok) abort(); }
static void one(const unsigned char *input, unsigned n, int null_input) {
  unsigned first[12], after[12], k=0;
  for (unsigned i=0; i<n;) {
    while (i<n && input[i]=='/') ++i;
    if (i==n) break;
    first[k]=i;
    while (i<n && input[i]!='/') ++i;
    after[k++]=i;
  }
  for (unsigned op=0;op<3;op++) {
    unsigned char b[32],expected[32];
    memset(b,0xad,sizeof b); memcpy(b+3,input,n); b[3+n]=0;
    memcpy(expected,b,sizeof b);
    char *src=null_input?NULL:(char*)b+3;
    int offset=-1; const char *literal=NULL;
    if (!n) literal=".";
    else if (op!=1) {
      offset=k?(int)first[k-1]:0;
      unsigned stop=k?after[k-1]:1;
      while (stop<n) expected[3+stop++]=0;
    } else if (k<2) literal=(input[0]=='/')?"/":".";
    else {offset=0;expected[3+after[k-2]]=0;}
    int mark=(int)(123+op);errno=mark;
    char *out=op==1?dirname(src):op==0?basename(src):__xpg_basename(src);
    require(errno==mark && out && !memcmp(b,expected,sizeof b));
    if (offset>=0) require(src && out==src+offset && !strcmp(out,(char*)expected+3+offset));
    else require(!strcmp(out,literal) && ((uintptr_t)out<(uintptr_t)b || (uintptr_t)out>=(uintptr_t)b+sizeof b));
    ++rows;
  }
  if (!null_input) for (unsigned j=0;j<=n+2;j++) {
    unsigned char b[32];memset(b,0xb7,sizeof b);memcpy(b+2,input,n);b[n+2]=0;
    unsigned char before[32];memcpy(before,b,sizeof b);
    char *out=j==n+2?strdup((char*)b+2):strndup((char*)b+2,j);
    size_t m=j<n?j:n;
    require(out && (uintptr_t)out!=(uintptr_t)b+2 && !memcmp(out,input,m) && out[m]==0 && !memcmp(b,before,sizeof b));
    if (m) {out[m-1]^=1;require(!memcmp(b,before,sizeof b));}
    free(out);++rows;
  }
}
int main(void) {
  const unsigned char alphabet[]={'/', 'x', 0xe5};
  unsigned char s[12]={0};
  one(s,0,1);
  unsigned total=1;
  for(unsigned n=0;n<=8;n++,total*=3)
    for(unsigned id=0;id<total;id++){
      unsigned t=id;
      for(unsigned j=0;j<n;j++){s[j]=alphabet[t%3];t/=3;}
      one(s,n,0);
    }
  printf("PASS exact libgen and duplicate images: %u rows\n",rows);
  return 0;
}
