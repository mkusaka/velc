// Reuse the guarded page allocator, owner check, PRNG and assertion counter.
#define main original_guard_main
#include "../strings/differential.c"
#undef main

struct binary_api {
  void *(*chr)(const void *,int,size_t), *(*rchr)(const void *,int,size_t);
  void *(*stop)(void *,const void *,int,size_t), *(*pcpy)(void *,const void *,size_t);
  void *(*find)(const void *, size_t, const void *, size_t);
  int (*cmp)(const void *, const void *, size_t);
  void (*copy)(const void *, void *, size_t);
  void (*zero)(void *, size_t), (*wipe)(void *, size_t);
};
static struct binary_api bind_binary(const char *path) {
  void *h=dlopen(path,RTLD_LOCAL|RTLD_NOW);
  if (!h) fail(dlerror());
  #define GET(name) owned(h,#name,path)
  return (struct binary_api){GET(memchr),GET(memrchr),GET(memccpy),GET(mempcpy),
      GET(memmem),GET(bcmp),GET(bcopy),GET(bzero),GET(explicit_bzero)};
  #undef GET
}
static void binary(char *p, size_t n, unsigned bits) {
  for(size_t j=0;j<n;j++) p[j]=(bits>>j)&1 ? (char)0xff : 0;
}
static void *find_slow(char *a,size_t n,char *b,size_t m) {
  if(m>n) return NULL;
  for (size_t i=0; i<=n-m; i++) if(!memcmp(a+i,b,m)) return a+i;
  return NULL;
}
static int offsets(char *a, void *p, char *b, void *q) {
  return (!p&&!q) || (p && q && ((char *)p-a)==((char *)q-b));
}

int main(int argc,char **argv) {
  if (argc!=3) fail("usage: test candidate.so exact-musl.so");
  pg=(size_t)sysconf(_SC_PAGESIZE);
  if(pg<4096) fail("page too small");
  struct binary_api a=bind_binary(argv[1]), b=bind_binary(argv[2]);
  char *h=page(),*needle=page(),*x=page(),*y=page();
  for(unsigned edge=0;edge<4;edge++) {
    for(size_t n=0;n<=10;n++) for(unsigned v=0;v<(1u<<n);v++) {
      char *s=at(h,n,edge);
      binary(s,n,v);
      for(size_t m=0;m<=7;m++) for(unsigned w=0;w<(1u<<m);w++) {
        char *t=at(needle,m,edge>>1);
        binary(t,m,w);
        void *expected=find_slow(s,n,t,m);
        CHECK(a.find(s,n,t,m)==expected && b.find(s,n,t,m)==expected,n,m);
      }
    }
    for(size_t k=0;k<3200;k++){
      size_t n=k<257?k:next()%(pg+1), m=next()%(pg+1);
      char *s=at(h,n,edge), *t=at(needle,m,edge>>1);
      char *l=at(x,n,edge>>1),*r=at(y,n,edge>>1);
      for(size_t j=0;j<n;j++) s[j]=(char)next();
      for(size_t j=0;j<m;j++) t[j]=(char)next();
      if(m<=n && (k&1)) memcpy(t,s+next()%(n-m+1),m);
      int c=(int)(next()&0x7ff)-1024;
      if(n && !(k%3)) c=(unsigned char)s[next()%n]-256;
      CHECK(a.find(s,n,t,m)==b.find(s,n,t,m),n,m);
      CHECK(a.chr(s,c,n)==b.chr(s,c,n),n,m);
      CHECK(a.rchr(s,c,n)==b.rchr(s,c,n),n,m);
      CHECK(a.cmp(s,t,n<m?n:m)==b.cmp(s,t,n<m?n:m),n,m);
      memset(x,0xa5,pg); memset(y,0xa5,pg);
      void *u=a.stop(l,s,c,n),*v=b.stop(r,s,c,n);
      CHECK(offsets(l,u,r,v) && !memcmp(x,y,pg),n,m);
      CHECK(a.pcpy(l,s,n)==l+n && b.pcpy(r,s,n)==r+n,n,m);
      CHECK(!memcmp(x,y,pg),n,m);
      size_t shift=n?next()%n:0;
      if(k&1) { a.copy(l,l+shift,n-shift); b.copy(r,r+shift,n-shift); }
      else { a.copy(l+shift,l,n-shift); b.copy(r+shift,r,n-shift); }
      CHECK(!memcmp(x,y,pg),n,shift);
      if(k&1) { a.zero(l,n); b.zero(r,n); }
      else { a.wipe(l,n); b.wipe(r,n); }
      CHECK(!memcmp(x,y,pg),n,m);
    }
  }
  // Protect the byte immediately following a sentinel: no read or write of
  // the unused suffix is necessary even when a larger count is supplied.
  for(size_t n=1;n<=129;n++) {
    char *s=h+pg-n,*d=x+pg-n;
    memset(s,17,n); s[n-1]=1;
    CHECK(a.chr(s,1,2*n)==s+n-1,n,0);
    CHECK(a.stop(d,s,1,2*n)==d+n && !memcmp(d,s,n),n,0);
  }
  size_t n=1u<<22,m=1u<<16;
  char *rep=calloc(1,n),*pat=calloc(1,m);
  if(!rep || !pat) fail("binary fixture");
  pat[m-1]=1;
  CHECK(!a.find(rep,n,pat,m),n,m);
  rep[n-1]=1;
  CHECK(a.find(rep,n,pat,m)==rep+n-m,n,m);
  free(rep); free(pat);
  printf("PASS binary memory: %zu assertions, 9 distinct public names; exact loader and independent oracle\n", checks);
  return 0;
}
