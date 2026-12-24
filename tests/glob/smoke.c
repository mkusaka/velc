#define _GNU_SOURCE
#include <glob.h>
#include <stdio.h>
#include <stdlib.h>
#include <errno.h>
#include <string.h>
#include <stdint.h>
#include <stddef.h>
#include <sys/types.h>
#include <pwd.h>
#include <pthread.h>
#include <sys/mman.h>
#include <unistd.h>
#define CHECK(x) do{if(!(x)){fprintf(stderr,"failed line %d %s\n",__LINE__,#x);return 1;}}while(0)
static uint64_t h;static unsigned long calls;static int abortcb;
static void u(uint64_t n){h=(h^n)*1099511628211ull;}
static void s(const char*p){while(*p)u((unsigned char)*p++);u(0);}
static int errcb(const char*p,int e){s(p);u(e);return abortcb;}
static int observation(const char *p,int flags,int ix){glob_t g;memset(&g,0xa5,sizeof g);g.gl_offs=ix%5;
 errno=27;int r=glob(p,flags,errcb,&g);int e=errno;u(r);u(e);u(g.gl_pathc);u(g.gl_offs);u(!!g.gl_pathv);++calls;
 CHECK(g.gl_pathc<500 && (!(flags&GLOB_DOOFFS) || g.gl_offs==(unsigned)(ix%5)));
 if(g.gl_pathv){for(size_t i=0;i<g.gl_offs;++i)CHECK(!g.gl_pathv[i]);
 for(size_t i=0;i<g.gl_pathc;++i){const char *x=g.gl_pathv[i+g.gl_offs];CHECK(x);s(x);}CHECK(g.gl_pathv[g.gl_offs+g.gl_pathc]==NULL);}
 globfree(&g);CHECK(g.gl_pathc==0 && !g.gl_pathv);globfree(&g);return 0;}
static void *deep(void*v){(void)v;char pattern[1400];char*p=pattern;for(int i=0;i<34;++i){memcpy(p,"d?/",3);p+=3;}strcpy(p,"x*");return (void*)(long)observation(pattern,0,2);}
int main(void){
 _Static_assert(sizeof(glob_t)==72 && offsetof(glob_t,gl_pathv)==8,"musl glob_t ABI");
 CHECK(setenv("HOME","dir2",1)==0);
 const char *pats[]={"","*",".*","?","??","[!a-z]*","[.[.]*","foo[","no/?.o","dir*//*.o","dir?/*","dir?/*/x*","./dir*/*","dir2/","dir2","dir2///","dir2/./*.o","dir2/../dir1/*","dir2\\/x*","dir*\\/x*","dir\\?/*","broken","broken/","link/","link//*","literal\\*","foo\\[","./\\*.o","literal**","x\\","[x]","[x","a-file/*","a-file/leaf","dir1/no-such","~/x*","~","~//","dir*/.*","dir*/../dir2/x*","dir*/[[:alpha:]]*","dir*/b[abc]?","A?","~very_fake_velc",0};
 int fs[]={0,GLOB_DOOFFS,GLOB_ERR,GLOB_PERIOD,GLOB_NOESCAPE,GLOB_NOCHECK,GLOB_MARK,GLOB_NOSORT,GLOB_MARK|GLOB_PERIOD,GLOB_TILDE|GLOB_MARK,GLOB_TILDE_CHECK|GLOB_DOOFFS|GLOB_NOCHECK};
#if !defined(ACCOUNT_WRAPPER)
 /* Never consult a real account database from fixtures. */
 pats[sizeof pats/sizeof *pats-2]=0;
#endif
 for(int cb=0;cb<2;++cb){abortcb=cb;for(int i=0;pats[i];++i)for(size_t j=0;j<sizeof fs/sizeof fs[0];++j){
 h=1469598103934665603ull;CHECK(!observation(pats[i],fs[j],i));printf("%d %d %d %016llx\n",i,cb,fs[j],(unsigned long long)h);}}
 const char* comps[]={"dir1","dir2","dir?","d[12]","dir*","link","broken","./dir2","dir[[:digit:]]","a-file","[no]","dir1//nested","dir*/*"};
 const char* ends[]={"*","?.o","*.[oa]","[[:lower:]]*","x??.o","no*","[!?x]*","z[","nested/*","*/","?.*","\\[","[a-z]*/x?","[[:digit:]]*"};
 uint32_t seed=0x81c9ae3;char pattern[128];for(int i=0;i<768;++i){seed=1664525*seed+1013904223;const char*a=comps[(seed>>4)%13];seed=1664525*seed+1013904223;const char*b=ends[(seed>>4)%14];snprintf(pattern,sizeof pattern,"%s%s%s",a,(seed>>29)&1?"//":"/",b);unsigned flags=(seed>>18)&(GLOB_MARK|GLOB_NOSORT|GLOB_DOOFFS|GLOB_NOCHECK|GLOB_ERR|GLOB_PERIOD|GLOB_NOESCAPE);abortcb=i%2;h=0;CHECK(!observation(pattern,flags,i));printf("generated %d %016llx\n",i,(unsigned long long)h);}
 char longpat[5400];memset(longpat,'x',sizeof longpat-1);longpat[sizeof longpat-1]=0;h=0;CHECK(!observation(longpat,0,2));printf("long %016llx\n",(unsigned long long)h);longpat[0]='[';longpat[sizeof longpat-2]=']';CHECK(!observation(longpat,0,2));printf("class %016llx\n",(unsigned long long)h);
 glob_t g={.gl_offs=3};CHECK(glob("dir2/*",GLOB_DOOFFS,0,&g)==0);size_t n=g.gl_pathc;CHECK(n>=2);char **ptr=g.gl_pathv;char *first=ptr[3];CHECK(glob("no-match-*",GLOB_DOOFFS|GLOB_APPEND,0,&g)==GLOB_NOMATCH&&g.gl_pathv==ptr&&g.gl_pathc==n);
 CHECK(!glob("dir1/*",GLOB_DOOFFS|GLOB_APPEND,0,&g)&&g.gl_pathc>n&&g.gl_pathv[3]==first);for(size_t i=0;i<g.gl_pathc;++i)s(g.gl_pathv[3+i]);globfree(&g);printf("append %016llx\n",(unsigned long long)h);
 /* Chain of 34 genuine directories; the production traversal uses heap frames. */
 pthread_t t;pthread_attr_t a; void*result;CHECK(!pthread_attr_init(&a));
#if defined(VELC_SMALL_STACK)
 long pg=sysconf(_SC_PAGESIZE);CHECK(pg>0);size_t sz=16384;unsigned char *addr=mmap(0,sz+2*pg,PROT_NONE,MAP_PRIVATE|MAP_ANONYMOUS,-1,0);CHECK(addr!=MAP_FAILED && !mprotect(addr+pg,sz,PROT_READ|PROT_WRITE) && !pthread_attr_setstack(&a,addr+pg,sz));
#endif
 CHECK(!pthread_create(&t,&a,deep,0));CHECK(!pthread_join(t,&result)&&!result);CHECK(!pthread_attr_destroy(&a));printf("deep %lu %016llx\n",calls,(unsigned long long)h);
 return 0;}
