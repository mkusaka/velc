#define _GNU_SOURCE
#include <glob.h>
#include <pwd.h>
#include <errno.h>
#include <stdlib.h>
#include <string.h>
#include <stdio.h>
#include <assert.h>
static long fail,seq;static int mon;static void *held[512];static unsigned n;
/* Calls that the allocator makes itself, as calloc of malloc, belong to the call of the library. */
static int inside;
void *__real_malloc(size_t);void *__real_realloc(void*,size_t);void *__real_calloc(size_t,size_t);void __real_free(void*);
static void track(void*p){if(!mon||inside||!p)return;assert(n<512);for(unsigned i=0;i<n;++i)assert(held[i]!=p);held[n++]=p;}
static int drop(void*p){if(!mon||inside||!p)return 0;for(unsigned i=0;i<n;++i)if(held[i]==p){held[i]=held[--n];return 1;}return 0;}
static int deny(void){if(mon && !inside && ++seq==fail){errno=ENOMEM;return 1;}return 0;}
void *__wrap_malloc(size_t x){if(deny())return NULL;++inside;void*p=__real_malloc(x);--inside;track(p);return p;}
void *__wrap_calloc(size_t x,size_t y){if(deny())return NULL;++inside;void*p=__real_calloc(x,y);--inside;track(p);return p;}
void *__wrap_realloc(void*p,size_t sz){if(deny())return NULL;int prev=drop(p);++inside;void*q=__real_realloc(p,sz);--inside;if(q)track(q);else if(prev)track(p);return q;}
void __wrap_free(void*p){drop(p);++inside;__real_free(p);--inside;}
static int fake(const char*name,struct passwd*pw,char*buf,size_t sz,struct passwd**r){*r=0;if(strcmp(name,"fixture"))return 0;if(sz<5)return ERANGE;memcpy(buf,"dir2",5);pw->pw_dir=buf;*r=pw;return 0;}
int __wrap_getpwuid_r(uid_t id,struct passwd*pw,char*b,size_t z,struct passwd**r){(void)id;return fake("fixture",pw,b,z,r);}
int __wrap_getpwnam_r(const char*s,struct passwd*pw,char*b,size_t z,struct passwd**r){return fake(s,pw,b,z,r);}
int main(void){
 assert(!unsetenv("HOME"));const char *home[]={"~fixture/x*","~/x*","~not-present/nope"};for(int i=0;i<3;++i){glob_t g={0};int r=glob(home[i],GLOB_TILDE,0,&g);
 if(i<2){assert(!r&&g.gl_pathc==2&&!strcmp(g.gl_pathv[0],"dir2/x34.o")&&!strcmp(g.gl_pathv[1],"dir2/x42.o"));}else assert(r==GLOB_NOMATCH && !g.gl_pathc);globfree(&g);}
 long total=0;for(long f=0;!f||f<=total;++f){glob_t g={.gl_offs=2};seq=0;mon=1;fail=0;assert(!glob("dir1/x*",GLOB_DOOFFS,0,&g));assert(g.gl_pathc==2);size_t old=g.gl_pathc;char**v=g.gl_pathv;char*x0=v[2];seq=0;fail=f;
 int r=glob("dir*/*",GLOB_APPEND|GLOB_DOOFFS|GLOB_ERR,0,&g);if(!f){total=seq;assert(!r&&total>10);}else if(r==GLOB_NOSPACE){assert(g.gl_pathv==v&&g.gl_pathc==old&&g.gl_pathv[2]==x0);}else{assert(r==0||r==GLOB_ABORTED);assert(g.gl_pathv[2]==x0);}
 globfree(&g);if(n){fprintf(stderr,"leak f=%ld n=%u r=%d\n",f,n,r);return 1;}mon=0;}
 printf("PASS synthetic account and %ld allocator rollback/release points\n",total);}
