#define main basic_main
#include "differential.c"
#undef main
#include <locale.h>

struct comp {
  char *(*idx)(const char *,int),*(*ridx)(const char *,int),*(*tok)(char *,const char *);
  int (*vers)(const char *,const char *),(*coll)(const char *,const char *);
  int (*lcoll)(const char *,const char *,locale_t);
  size_t (*xfrm)(char *,const char *,size_t),(*lxfrm)(char *,const char *,size_t,locale_t);
};
static struct comp get_compat(const char *path) {
  void *h=dlopen(path,RTLD_LOCAL|RTLD_NOW);
  if(!h) fail(dlerror());
  #define SYM(s) owned(h,#s,path)
  return (struct comp){SYM(index),SYM(rindex),SYM(strtok),SYM(strverscmp),
      SYM(strcoll),SYM(strcoll_l),SYM(strxfrm),SYM(strxfrm_l)};
  #undef SYM
}

static void eqtoken(char *x,char *u,char *y,char *v,size_t n,size_t m) {
  CHECK((!u && !v) || (u && v && (uintptr_t)u-(uintptr_t)x==(uintptr_t)v-(uintptr_t)y),n,m);
  CHECK(!memcmp(x,y,n+1),n,m);
}

int main(int argc,char **argv) {
  if(argc!=3) fail("usage: test DSO reference/libc.so (under exact musl loader)");
  pg=(size_t)sysconf(_SC_PAGESIZE);
  if(pg<4096) fail("unexpected page size");
  struct comp a=get_compat(argv[1]), b=get_compat(argv[2]);
  char *p=page(),*q=page(),*l=page(),*r=page();
  locale_t loc=newlocale(LC_ALL_MASK,"C",NULL);
  if(!loc) fail("C locale");
  char *x=at(l,2,1),*y=at(r,2,1);
  CHECK(a.xfrm(x,"A",3)==1 && b.xfrm(y,"A",3)==1 && !memcmp(x,y,2),1,3);
  *x=*y=0;
  CHECK(a.lxfrm(x,"A",3,loc)==1 && b.lxfrm(y,"A",3,loc)==1 && !memcmp(x,y,2),1,3);
  CHECK(a.xfrm(NULL,"A",1)==1 && b.xfrm(NULL,"A",1)==1,1,1);
  CHECK(a.lxfrm(NULL,"A",1,loc)==1 && b.lxfrm(NULL,"A",1,loc)==1,1,1);
  const size_t bulk=1024;
  char *key=at(p,bulk+1,1);
  fill(key,bulk); key[bulk]=0;
  x=at(l,bulk+1,1); y=at(r,bulk+1,1);
  CHECK(a.xfrm(x,key,bulk+2)==bulk && b.xfrm(y,key,bulk+2)==bulk,bulk,bulk+2);
  CHECK(!memcmp(x,key,bulk+1) && !memcmp(x,y,bulk+1),bulk,bulk+2);
  memset(x,0xa5,bulk+1);
  CHECK(a.lxfrm(x,key,bulk+2,loc)==bulk && b.lxfrm(y,key,bulk+2,loc)==bulk,bulk,bulk+2);
  CHECK(!memcmp(x,key,bulk+1) && !memcmp(x,y,bulk+1),bulk,bulk+2);
  const char digits[]="0000001112223344455.::::;6aA\x80\xff";
  const char *seq[]={"","0","00","000","01","1","2","9","10","99","104","a","1111","x9.019","x9.0009","x10.9","x04","\x80","9\x01"};
  for(size_t i=0;i<sizeof(seq)/sizeof(*seq);i++) for(size_t j=0;j<sizeof(seq)/sizeof(*seq);j++)
    CHECK(a.vers(seq[i],seq[j])==b.vers(seq[i],seq[j]),i,j);
  for(size_t i=0;i<68000;i++) {
    size_t n=next()%140,m=next()%140;
    char *s=at(p,n+1,i&1),*t=at(q,m+1,(i^1)&1);
    for(size_t j=0;j<n;j++) s[j]=digits[next()%(sizeof(digits)-1)];
    for(size_t j=0;j<m;j++) t[j]=digits[next()%(sizeof(digits)-1)];
    if(i%3==0) {
      size_t cap=n<m?n:m,pre=(cap?next()%cap:0);
      memcpy(t,s,pre);
    }
    s[n]=t[m]=0;
    CHECK(a.vers(s,t)==b.vers(s,t),n,m);
    CHECK(a.coll(s,t)==b.coll(s,t),n,m);
    CHECK(a.lcoll(s,t,loc)==b.lcoll(s,t,loc),n,m);
    int c=i%3?n?(unsigned char)s[next()%n]:0:0;
    CHECK(a.idx(s,c)==b.idx(s,c),n,m);
    CHECK(a.ridx(s,c)==b.ridx(s,c),n,m);
    char *x,*y;
    size_t cap=i%4?m:0;
    reset(l,r,&x,&y,cap,i&1);
    CHECK(a.xfrm(x,s,cap)==b.xfrm(y,s,cap),n,m);
    verify_copy(x,y,cap,x,y,n,m);
    reset(l,r,&x,&y,cap,i&1);
    CHECK(a.lxfrm(x,s,cap,loc)==b.lxfrm(y,s,cap,loc),n,m);
    verify_copy(x,y,cap,x,y,n,m);
    if(i%3==0) {
      reset(l,r,&x,&y,n+1,i&1);
      memcpy(x,s,n+1);memcpy(y,s,n+1);
      for(size_t j=0;j<n+2;j++) {
        char *u=a.tok(j?NULL:x,t),*v=b.tok(j?NULL:y,t);
        eqtoken(x,u,y,v,n,m);
        if(!u) break;
      }
    }
  }
  freelocale(loc);
  printf("PASS: %zu assertions; eight extra compatibility aliases/APIs bound to candidate ELF\n",checks);
}
