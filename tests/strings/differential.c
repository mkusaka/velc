#define _GNU_SOURCE
#include <dlfcn.h>
#include <errno.h>
#include <inttypes.h>
#include <stdio.h>
#include <stdlib.h>
#include <stdint.h>
#include <string.h>
#include <sys/mman.h>
#include <sys/stat.h>
#include <sys/wait.h>
#include <unistd.h>

struct api {
  size_t (*len)(const char *), (*nlen)(const char *, size_t);
  int (*cmp)(const char *, const char *), (*ncmp)(const char *, const char *, size_t);
  char *(*chr)(const char *,int), *(*chrnul)(const char *,int), *(*rchr)(const char *,int);
  char *(*cpy)(char *,const char *), *(*pcpy)(char *,const char *);
  char *(*ncpy)(char *,const char *, size_t), *(*pncpy)(char *,const char *, size_t);
  char *(*cat)(char *,const char *), *(*ncat)(char *,const char *,size_t);
  size_t (*spn)(const char *,const char *), (*cspn)(const char *,const char *);
  char *(*pbrk)(const char *,const char *);
  void *(*mem)(const void *,int,size_t);
};

static size_t checks, pg;
static struct api candidate, ref;
static unsigned scanned;
static void fail(const char *msg) { fprintf(stderr, "%s\n",msg); exit(1); }
static void *owned(void *h, const char *name, const char *path) {
  void *p=dlsym(h,name);
  Dl_info info;
  struct stat want, got;
  if (!p || !dladdr(p,&info) || stat(path,&want) || stat(info.dli_fname,&got) ||
      want.st_dev!=got.st_dev || want.st_ino!=got.st_ino) {
    fprintf(stderr,"%s not owned by %s (actual %s)\n",name,path,
        p && dladdr(p,&info) ? info.dli_fname : "<unresolved>");
    exit(2);
  }
  return p;
}
static struct api bind(const char *path) {
  void *h=dlopen(path,RTLD_LOCAL|RTLD_NOW);
  if (!h) fail(dlerror());
  #define SYM(s) owned(h,#s,path)
  return (struct api){SYM(strlen),SYM(strnlen),SYM(strcmp),SYM(strncmp),
    SYM(strchr),SYM(strchrnul),SYM(strrchr),SYM(strcpy),SYM(stpcpy),SYM(strncpy),SYM(stpncpy),
    SYM(strcat),SYM(strncat),SYM(strspn),SYM(strcspn),SYM(strpbrk),SYM(memchr)};
  #undef SYM
}

static uint64_t state = UINT64_C(0x193f83a24bdc9871);
static unsigned next(void) {
  state ^= state<<13; state ^= state>>7; state ^= state<<17; return (unsigned)state;
}
static char *page(void) {
  char *p=mmap(NULL,pg*3,PROT_NONE,MAP_PRIVATE|MAP_ANONYMOUS,-1,0);
  if (p==MAP_FAILED || mprotect(p+pg,pg,PROT_READ|PROT_WRITE)) fail("guard mapping");
  return p+pg;
}
static char *at(char *p,size_t n,unsigned skew) { return skew%2?p+pg-n:p; }
static void fill(char *s,size_t n) { for(size_t j=0;j<n;j++) s[j]=(char)(1+next()%255); }
static void check(int ok,const char *test,size_t n,size_t m) {
  checks++;
  if(!ok) { fprintf(stderr,"%s failed (n=%zu,m=%zu,check=%zu)\n",test,n,m,checks); exit(3); }
}
#define CHECK(x,n,m) check((x),#x,(n),(m))
static void verify_copy(char *l,char *r,size_t cap,char *p,char *q,size_t n,size_t m) {
  CHECK((uintptr_t)p-(uintptr_t)l<=cap && (uintptr_t)q-(uintptr_t)r<=cap && (uintptr_t)p-(uintptr_t)l==(uintptr_t)q-(uintptr_t)r,n,m);
  CHECK(!memcmp(l,r,cap),n,m);
  if(cap>0 && cap<pg && (uintptr_t)l%pg!=0) {
    // End-adjacent output: Leading canary is in-page, trailing byte is protected.
    CHECK(l[-1]==(char)0xa5,n,m);
  } else if(cap>0 && cap<pg) {
    CHECK(l[cap]==(char)0xa5,n,m);
  }
}
static void reset(char *l,char *r,char **la,char **ra,size_t cap,unsigned skew) {
  memset(l,0xa5,pg); memset(r,0xa5,pg);
  *la=at(l,cap,skew); *ra=at(r,cap,skew^1);
}
// Vary the ignored prefix and suffix independently of the live bytes. The
// final offset zero puts the last promised byte directly against PROT_NONE.
static int scan_edges(const struct api *f) {
  pid_t child=fork();
  if(child<0) fail("fork");
  if(!child) {
    checks=0;
    char *a=page()+pg, *b=page()+pg, *out=page()+pg;
    for(size_t n=0;n<=128;n++) for(size_t off=0;off<16;off++) {
      char *s=a-off-n-1;
      for(size_t other=0;other<16;other++) {
        char *t=b-other-n-1;
        for(int poison=0;poison<2;poison++) {
          memset(s-16,poison?0xff:0,16+n+1+off);
          memset(t-16,poison?0:0xff,16+n+1+other);
          memset(s,'x',n); memset(t,'x',n);
          s[n]=t[n]=0;
          errno=EDOM;
          CHECK(f->cmp(s,t)==0 && errno==EDOM,n,off);
          CHECK(f->ncmp(s,t,SIZE_MAX)==0 && errno==EDOM,n,off);
          if(n) {
            t[n-1]=(char)0xff;
            CHECK(f->cmp(s,t)=='x'-255 && errno==EDOM,n,off);
            CHECK(f->ncmp(s,t,n)=='x'-255 && errno==EDOM,n,off);
            CHECK(f->ncmp(s,t,n-1)==0 && errno==EDOM,n,off);
            t[n-1]='x';
          }
          if(mprotect(a-pg,pg,PROT_READ)) fail("protect source");
          for(int end=0;end<2;end++) {
            char *d=out-other-n-1;
            memset(d-1,0xa5,n+2+other);
            char *ret=(end?f->pcpy:f->cpy)(d,s);
            CHECK(ret==d+(end?n:0) && errno==EDOM,n,other);
            CHECK(!memcmp(s,d,n+1) && d[-1]==(char)0xa5,n,off);
            for(size_t k=1;k<=other;k++) if(d[n+k]!=(char)0xa5) fail("write past nul");
          }
          if(mprotect(a-pg,pg,PROT_READ|PROT_WRITE)) fail("restore source");
          if(other!=off) continue;
          CHECK(f->len(s)==n && errno==EDOM,n,off);
          CHECK(f->nlen(s,SIZE_MAX)==n && errno==EDOM,n,off);
          CHECK(f->mem(s,0,SIZE_MAX)==s+n && errno==EDOM,n,off);
          CHECK(f->chr(s,0)==s+n && errno==EDOM,n,off);
          CHECK(f->chr(s,-1)==NULL && errno==EDOM,n,off);
          CHECK(f->rchr(s,256)==s+n && errno==EDOM,n,off);
          CHECK(f->rchr(s,-1)==NULL && errno==EDOM,n,off);
          CHECK(f->rchr(s,'x')==(n?s+n-1:NULL) && errno==EDOM,n,off);
          if(n>=32) {
            s[0]=(char)0xff; s[n-32]=(char)0xff;
            CHECK(f->rchr(s,-1)==s+n-32 && errno==EDOM,n,off);
            s[0]='x'; s[n-32]='x';
          }
          CHECK(f->chrnul(s,255)==s+n && errno==EDOM,n,off);
          for(size_t k=0;k<=n+1;k++) {
            CHECK(f->nlen(s,k)==(k<n?k:n) && errno==EDOM,n,k);
            CHECK(f->mem(s,0,k)==(k>n?s+n:NULL) && errno==EDOM,n,k);
            CHECK(f->ncmp(s,t,k)==0 && errno==EDOM,n,k);
          }
          if(n) {
            s[n-1]=(char)0xff;
            CHECK(f->chr(s,-1)==s+n-1 && errno==EDOM,n,off);
            CHECK(f->chrnul(s,255)==s+n-1 && errno==EDOM,n,off);
            s[n-1]='x';
          }
          s[n]=t[n]=(char)0xff;
          CHECK(f->mem(s,-1,SIZE_MAX)==s+n && errno==EDOM,n,off);
          CHECK(f->nlen(s,n+1)==n+1 && errno==EDOM,n,off);
          CHECK(f->ncmp(s,t,n+1)==0 && errno==EDOM,n,off);
          CHECK(f->mem(s,0,n+1)==NULL && errno==EDOM,n,off);
        }
      }
    }
    if(checks!=1195520+129*16*16*2*4+(129*3+97)*16*2) fail("incomplete guarded scan count");
    _exit(0);
  }
  int status;
  if(waitpid(child,&status,0)!=child) fail("waitpid");
  if(!status) scanned |= f==&ref ? 1u : f==&candidate ? 2u : 0u;
  return status;
}
static void exercise(void) {
  char *a=page(),*b=page(),*l=page(),*r=page();
  size_t before=checks;
  for(unsigned count=1;count<=2;count++) for(unsigned c=1;c<=255;c++) {
    char *s=at(a,1026,1), *set=at(b,count+1,1);
    memset(s,c,1024);s[1024]=(char)(c==255?1:c+1);s[1025]=0;
    memset(set,c,count);set[count]=0;
    CHECK(candidate.spn(s,set)==1024,c,count);
    memset(set,(unsigned char)s[1024],count);
    CHECK(candidate.cspn(s,set)==1024,c,count);
    CHECK(candidate.pbrk(s,set)==s+1024,c,count);
    s[1024]=0;
    CHECK(candidate.cspn(s,set)==1024,c,count);
    CHECK(!candidate.pbrk(s,set),c,count);
    if(count==2) {
      s[1024]=(char)(c==255?1:c+1);
      set[0]=(char)(c>=254?c-253:c+2);set[1]=s[1024];
      CHECK(candidate.cspn(s,set)==1024,c,count);
      CHECK(candidate.pbrk(s,set)==s+1024,c,count);
      set[0]=(char)c;
      CHECK(candidate.spn(s,set)==1025,c,count);
    }
  }
  char *subject=at(a,1026,1), *empty=at(b,1,1);
  memset(subject,'x',1025);subject[1025]=*empty=0;
  CHECK(candidate.cspn(subject,empty)==1025,1025,0);
  CHECK(!candidate.pbrk(subject,empty),1025,0);
  if(checks-before!=2*255*5+255*3+2) fail("missing guarded set cases");
  for (size_t i=0;i<45000;i++) {
    size_t n=i<520?i%65:next()%1024, m=i%5?next()%384:n;
    char *s=at(a,n+1,(unsigned)i), *t=at(b,m+1,(unsigned)i^1);
    fill(s,n); s[n]=0;
    if (i%5) fill(t,m); else for(size_t j=0;j<m;j++) t[j]=s[j];
    t[m]=0;
    if(n && n==m && i%7==0) t[next()%n]=(char)(1+next()%255);
    CHECK(candidate.len(s)==ref.len(s),n,m);
    CHECK(candidate.cmp(s,t)==ref.cmp(s,t),n,m);
    for(unsigned j=0;j<4;j++) {
      size_t k=(size_t[]){0,n,n+1,next()%1500}[j];
      CHECK(candidate.nlen(s,k)==ref.nlen(s,k),n,m);
      CHECK(candidate.ncmp(s,t,k)==ref.ncmp(s,t,k),n,m);
      int c=(int[]){0,-1,(int)(next()%1024)-512,n?(unsigned char)s[next()%n]:0}[j];
      CHECK(candidate.chr(s,c)==ref.chr(s,c),n,m);
      CHECK(candidate.chrnul(s,c)==ref.chrnul(s,c),n,m);
      CHECK(candidate.rchr(s,c)==ref.rchr(s,c),n,m);
    }
    CHECK(candidate.spn(s,t)==ref.spn(s,t),n,m);
    CHECK(candidate.cspn(s,t)==ref.cspn(s,t),n,m);
    CHECK(candidate.pbrk(s,t)==ref.pbrk(s,t),n,m);
    if(mprotect(a,pg,PROT_READ)) fail("protect source");
    char *x,*y, *p,*q;
    size_t cap=n+1;
    reset(l,r,&x,&y,cap,i&1);
    p=candidate.cpy(x,s);q=ref.cpy(y,s);
    verify_copy(x,y,cap,p,q,n,m);
    reset(l,r,&x,&y,cap,i&1);
    p=candidate.pcpy(x,s);q=ref.pcpy(y,s);
    verify_copy(x,y,cap,p,q,n,m);
    cap=m;
    reset(l,r,&x,&y,cap,i&1);
    p=candidate.ncpy(x,s,m);q=ref.ncpy(y,s,m);
    verify_copy(x,y,cap,p,q,n,m);
    reset(l,r,&x,&y,cap,i&1);
    p=candidate.pncpy(x,s,m);q=ref.pncpy(y,s,m);
    verify_copy(x,y,cap,p,q,n,m);
    cap=n+m+1;
    reset(l,r,&x,&y,cap,i&1);
    memcpy(x,t,m+1); memcpy(y,t,m+1);
    p=candidate.cat(x,s);q=ref.cat(y,s);
    verify_copy(x,y,cap,p,q,n,m);
    size_t append=n>0?(size_t)(next()%(n+2)):0;
    cap=m+(append<n?append:n)+1;
    reset(l,r,&x,&y,cap,i&1);
    memcpy(x,t,m+1); memcpy(y,t,m+1);
    p=candidate.ncat(x,s,append);q=ref.ncat(y,s,append);
    verify_copy(x,y,cap,p,q,n,m);
    if(mprotect(a,pg,PROT_READ|PROT_WRITE)) fail("restore source");
    // A bounded call must not read a terminator after its n-byte extent.
    if (n>0) {
      s=at(a,n,1); t=at(b,n,1);
      fill(s,n); memcpy(t,s,n);
      CHECK(candidate.nlen(s,n)==ref.nlen(s,n),n,m);
      CHECK(candidate.ncmp(s,t,n)==ref.ncmp(s,t,n),n,m);
      cap=n;
      reset(l,r,&x,&y,cap,1);
      p=candidate.pncpy(x,s,n);q=ref.pncpy(y,s,n);
      verify_copy(x,y,cap,p,q,n,m);
    }
  }
  // Exhaustive exact numerical outcomes and high-bit ordering.
  for(unsigned a=1;a<=255;a++) for(unsigned b=1;b<=255;b++) {
    const char x[]={(char)a,0}, y[]={(char)b,0};
    CHECK(candidate.cmp(x,y)==ref.cmp(x,y),a,b);
    CHECK(candidate.ncmp(x,y,1)==ref.ncmp(x,y,1),a,b);
  }
}
int main(int argc, char **argv) {
  if(argc!=3) fail("usage: test DSO reference/libc.so (under exact musl loader)");
  pg=(size_t)sysconf(_SC_PAGESIZE);
  if(pg<4096) fail("unexpected page size");
  candidate=bind(argv[1]); ref=bind(argv[2]);
  if(candidate.len==ref.len || candidate.nlen==ref.nlen || candidate.cmp==ref.cmp ||
     candidate.ncmp==ref.ncmp || candidate.chr==ref.chr || candidate.chrnul==ref.chrnul ||
     candidate.rchr==ref.rchr || candidate.cpy==ref.cpy || candidate.pcpy==ref.pcpy || candidate.mem==ref.mem) fail("guarded scans need distinct implementations");
  int musl=scan_edges(&ref), velc=scan_edges(&candidate);
  if(musl || velc) {
    fprintf(stderr,"guarded scans: musl status %d, velc status %d\n",musl,velc);
    return 1;
  }
  if(scanned!=3) fail("guarded scans need both reference and candidate");
  exercise();
  printf("PASS: %zu checks; 17 candidate bindings owned by exact ELF; comparison exact numerically\n",checks);
  return 0;
}
