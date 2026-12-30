#define main basic_main
#include "differential.c"
#undef main
#include <locale.h>

struct extapi {
  char *(*find)(const char *,const char *), *(*ifind)(const char *,const char *);
  char *(*sep)(char **,const char *), *(*tok)(char *,const char *,char **);
  size_t (*lcpy)(char *,const char *,size_t), (*lcat)(char *,const char *,size_t);
  int (*icmp)(const char *,const char *), (*nicmp)(const char *,const char *,size_t);
  int (*icmp_l)(const char *,const char *, locale_t);
  int (*nicmp_l)(const char *,const char *,size_t,locale_t);
  void *(*binary)(const void *,size_t,const void *,size_t);
};
static struct extapi extbind(const char *path) {
  void *h=dlopen(path,RTLD_LOCAL|RTLD_NOW);
  if(!h) fail(dlerror());
  #define SYM(s) owned(h,#s,path)
  return (struct extapi){SYM(strstr),SYM(strcasestr),SYM(strsep),SYM(strtok_r),
      SYM(strlcpy),SYM(strlcat),SYM(strcasecmp),SYM(strncasecmp),
      SYM(strcasecmp_l),SYM(strncasecmp_l),SYM(memmem)};
  #undef SYM
}
static void eqoffset(const char *l,const char *x,const char *r,const char *y,size_t n,size_t m) {
  CHECK((!x && !y) || (x && y && (uintptr_t)x-(uintptr_t)l==(uintptr_t)y-(uintptr_t)r),n,m);
}
static void str_exercise(struct extapi cand,struct extapi base) {
  char *a=page(),*b=page(),*l=page(),*r=page();
  locale_t loc=newlocale(LC_ALL_MASK,"C",NULL);
  if(!loc) fail("C locale");
  // Overlapping suffixes share the terminator at the guard page. The first
  // match can precede the needle itself, as in find(s,s+2).
  char *s=at(a,6,1);
  memcpy(s,"ababa",6);
  static const signed char first[6][6]={
      {0,1,0,1,0,0},{-1,1,2,1,2,1},{-1,-1,2,3,2,2},
      {-1,-1,-1,3,4,3},{-1,-1,-1,-1,4,4},{-1,-1,-1,-1,-1,5}};
  for(size_t i=0;i<=5;i++) for(size_t j=0;j<=5;j++)
    CHECK(cand.find(s+i,s+j)==(first[i][j]<0?NULL:s+first[i][j]),5-i,5-j);
  size_t before=checks;
  for(size_t m=1;m<=33;m++) {
    char *s=at(a,97,1),*t=at(b,m,1);
    memset(s,'a',97);memset(t,'a',m);t[m-1]='b';
    CHECK(!cand.binary(s,97,t,m),97,m);
    s[96]='b';CHECK(cand.binary(s,97,t,m)==s+97-m,97,m);
    s[1]=0;s[m+2]='b';CHECK(cand.binary(s,97,t,m)==s+3,97,m);
    t[m-1]=0;s[m+2]=0;
    CHECK(cand.binary(s,97,t,m)==base.binary(s,97,t,m),97,m);
    CHECK(cand.binary(s,0,t,0)==s,0,m);
  }
  for(size_t m=1;m<=33;m++) {
    char *s=at(a,66,1),*t=at(b,m+1,1);
    memset(s,'a',65);s[65]=0;
    memset(t,'a',m);t[m-1]='b';t[m]=0;
    CHECK(!cand.find(s,t),65,m);
    s[64]='b';CHECK(cand.find(s,t)==s+65-m,65,m);
    s[m]='b';CHECK(cand.find(s,t)==s+1,65,m);
    t[m-1]='B';CHECK(cand.ifind(s,t)==s+1,65,m);
    t[m-1]=1;CHECK(!cand.ifind(s,t),65,m);
  }
  if(checks-before!=33*(5+5)) fail("missing guarded substring cases");
  for(size_t n=0;n<8;n++) for(size_t m=0;m<7;m++)
  for(unsigned i=0;i<(1u<<n);i++) for(unsigned j=0;j<(1u<<m);j++) {
    char s[8],t[7];
    for(size_t k=0;k<n;k++) s[k]=(i&(1u<<k))?'a':'B';
    for(size_t k=0;k<m;k++) t[k]=(j&(1u<<k))?'A':'b';
    s[n]=0;t[m]=0;
    CHECK(cand.find(s,t)==base.find(s,t),n,m);
    CHECK(cand.ifind(s,t)==base.ifind(s,t),n,m);
    for(size_t k=0;k<n;k++) s[k]=(i&(1u<<k))?'A':'b';
    CHECK(cand.find(s,t)==base.find(s,t),n,m);
  }
  for (size_t i=0;i<36000;i++) {
    size_t n=i%8?next()%850:next()%32, m=i%7?next()%64:n;
    char *s=at(a,n+1,i&1),*t=at(b,m+1,(i^1)&1);
    const char alphabet[]="AAAaaaaabbcCcCDdD!!!\x80\xff";
    for(size_t j=0;j<n;j++) s[j]=alphabet[next()%(sizeof(alphabet)-1)];
    for(size_t j=0;j<m;j++) t[j]=alphabet[next()%(sizeof(alphabet)-1)];
    s[n]=t[m]=0;
    if(i%3==0 && n>=m) memcpy(t,s+next()%(n-m+1),m);
    if(i%3==1 && n>=m) for(size_t k=0;k<m;k++) t[k]=(k%5?t[k]:'a');
    CHECK(cand.find(s,t)==base.find(s,t),n,m);
    CHECK(cand.ifind(s,t)==base.ifind(s,t),n,m);
    CHECK(cand.icmp(s,t)==base.icmp(s,t),n,m);
    CHECK(cand.icmp_l(s,t,loc)==base.icmp_l(s,t,loc),n,m);
    size_t k=i%6?next()%1200:0;
    CHECK(cand.nicmp(s,t,k)==base.nicmp(s,t,k),n,m);
    CHECK(cand.nicmp_l(s,t,k,loc)==base.nicmp_l(s,t,k,loc),n,m);
    char *x,*y;
    reset(l,r,&x,&y,k,i&1);
    CHECK(cand.lcpy(x,s,k)==base.lcpy(y,s,k),n,m);
    verify_copy(x,y,k,x,y,n,m);
    reset(l,r,&x,&y,k,i&1);
    if (k) {
      // Half the time provide no nul within the destination bound.
      size_t pre=(i%2 || k<m+1)?k:m+1;
      if (pre==m+1) { memcpy(x,t,pre); memcpy(y,t,pre); }
    }
    CHECK(cand.lcat(x,s,k)==base.lcat(y,s,k),n,m);
    verify_copy(x,y,k,x,y,n,m);
    if(i%3==0) {
      reset(l,r,&x,&y,n+1,i&1);
      memcpy(x,s,n+1);memcpy(y,s,n+1);
      char *xc=x,*yc=y;
      for(size_t j=0;j<n+2;j++) {
        char *u=cand.sep(&xc,t),*v=base.sep(&yc,t);
        eqoffset(x,u,y,v,n,m);eqoffset(x,xc,y,yc,n,m);
        CHECK(!memcmp(x,y,n+1),n,m);
        if(!u) break;
      }
      reset(l,r,&x,&y,n+1,i&1);
      memcpy(x,s,n+1);memcpy(y,s,n+1);
      xc=yc=NULL;
      for(size_t j=0;j<n+2;j++) {
        char *u=cand.tok(j?NULL:x,t,&xc),*v=base.tok(j?NULL:y,t,&yc);
        eqoffset(x,u,y,v,n,m);eqoffset(x,xc,y,yc,n,m);
        CHECK(!memcmp(x,y,n+1),n,m);
        if(!u) break;
      }
    }
  }
  // Repeated prefixes plus a nonmatching tail: exercises periodic skip logic.
  size_t n=4194304,m=32768;
  char *h=malloc(n+1),*p=malloc(m+1);
  if(!h || !p) fail("allocation");
  memset(h,'a',n);h[n]=0;
  memset(p,'a',m);p[m-1]='B';p[m]=0;
  CHECK(cand.find(h,p)==NULL,n,m);CHECK(cand.ifind(h,p)==NULL,n,m);
  h[n-1]='b';CHECK(cand.ifind(h,p)==h+n-m,n,m);
  free(h);free(p);freelocale(loc);
}
int main(int argc,char **argv) {
  if(argc!=3) fail("usage: test DSO reference/libc.so (under exact musl loader)");
  pg=(size_t)sysconf(_SC_PAGESIZE);
  if(pg<4096) fail("unexpected page size");
  str_exercise(extbind(argv[1]),extbind(argv[2]));
  printf("PASS: %zu checks; 11 extended symbols bound to actual candidate ELF\n",checks);
}
