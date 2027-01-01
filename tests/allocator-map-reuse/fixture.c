#define _GNU_SOURCE 1
#include <stdlib.h>
#include <fcntl.h>
#include <malloc.h>
#include <stdint.h>
#include <string.h>
#include <sys/mman.h>
#include <sys/resource.h>
#include <sys/wait.h>
#include <unistd.h>
#include <errno.h>
#include <pthread.h>
#include <sched.h>
static int mapped(uintptr_t addr){
 unsigned char state;
 if(mincore((void *)(addr&~(uintptr_t)4095),4096,&state)==0)return 1;
 return errno==ENOMEM ? 0:-1;
}
static uintptr_t live[4];
static pthread_barrier_t barrier;
static int meet(void){
 int r=pthread_barrier_wait(&barrier);
 return r!=0 && r!=PTHREAD_BARRIER_SERIAL_THREAD;
}
static void *rotate(void *arg){
 const unsigned char tag=*(unsigned char *)arg;
 for(unsigned i=0;i<1200;i++){
   const size_t sizes[]={4376,16384,32768,65536,131072};
   const size_t count=sizeof sizes/sizeof sizes[0];
   size_t n=sizes[i%count];
   unsigned char *p=malloc(n+(i&31));
   if(!p)return (void *)1;
   if(i<count){
      unsigned self=tag-81u;
      live[self]=(uintptr_t)p;
      if(meet())abort();
      for(unsigned j=0;j<4;j++)if(j!=self&&live[j]==live[self])abort();
      if(meet())abort();
   }
   p[0]=tag;p[n-1]=(unsigned char)i;
   if((i&7)==0)sched_yield();
   if(p[0]!=tag||p[n-1]!=(unsigned char)i)return (void *)2;
   free(p);
 }
 return NULL;
}
// Run before any five-page mapping can be cached. Leave exactly enough
// address space for the original request, not its preferred extent.
static int fallback(void){
 long page=sysconf(_SC_PAGESIZE);
 if(page<=0)return 40;
 long pages=(12288+page-1)/page;
 if(pages*page>=20480)return 0; // Both extents use one large kernel page.
 int fd=open("/proc/self/statm",O_RDONLY);
 char buf[80];
 if(fd<0)return 41;
 ssize_t n=read(fd,buf,sizeof buf-1);
 if(close(fd)||n<=0)return 42;
 buf[n]=0;
 char *end;
 unsigned long current=strtoul(buf,&end,10);
 if(!current||*end!=' ')return 43;
 struct rlimit r;
 if(getrlimit(RLIMIT_AS,&r))return 44;
 r.rlim_cur=(current+pages)*page;
 if(setrlimit(RLIMIT_AS,&r))return 45;
 if(mmap(NULL,20480,PROT_NONE,MAP_ANONYMOUS|MAP_PRIVATE,-1,0)!=MAP_FAILED||errno!=ENOMEM)return 46;
 errno=EDOM;
 unsigned char *p=malloc(8192);
 if(!p||errno!=EDOM||malloc_usable_size(p)!=8192)return 47;
 p[0]=31;p[8191]=87;
 if(malloc(8192)||errno!=ENOMEM||p[0]!=31||p[8191]!=87)return 48;
 free(p);
 return 0;
}
static int pressure(void){
 unsigned char *p=malloc(65536);
 if(!p)return 30;
 p[0]=45;p[65535]=87;
 struct rlimit r;
 if(getrlimit(RLIMIT_AS,&r))return 31;
 r.rlim_cur=1;
 if(setrlimit(RLIMIT_AS,&r))return 32;
 errno=0;
 if(realloc(p,1024u*1024u*1024u)||errno!=ENOMEM||p[0]!=45||p[65535]!=87)return 33;
 free(p);return 0;
}
static int aligned_page(int reuse){
 void *p=NULL,*q=NULL;
 if(posix_memalign(&p,64,512)||posix_memalign(&q,128,777)||p==q)return 60;
 uintptr_t first=(uintptr_t)p, second=(uintptr_t)q;
 memset(p,0x5a,512);memset(q,0x6b,777);
 free(p);free(q);
 if(mapped(first)!=reuse||mapped(second)!=0)return 61;
 pid_t child=fork();
 if(child<0)return 62;
 if(!child){
   if(posix_memalign(&p,256,513)||((uintptr_t)p&255)||malloc_usable_size(p)!=513)_exit(63);
   if(reuse&&((uintptr_t)p&~(uintptr_t)4095)!=(first&~(uintptr_t)4095))_exit(64);
   memset(p,0x7c,513);free(p);_exit(0);
 }
 int status;
 if(waitpid(child,&status,0)!=child||status)return 65;
 if(posix_memalign(&p,128,512)||((uintptr_t)p&127)||malloc_usable_size(p)!=512)return 66;
 if(reuse&&((uintptr_t)p&~(uintptr_t)4095)!=(first&~(uintptr_t)4095))return 67;
 memset(p,0x18,512); q=realloc(p,8096);
 if(!q||((unsigned char *)q)[0]!=0x18||((unsigned char *)q)[511]!=0x18)return 68;
 free(q);
 return 0;
}
int main(int argc,char **argv){
 if(argc!=2||(strcmp(argv[1],"pool")&&strcmp(argv[1],"direct")))return 19;
 int reuse=!strcmp(argv[1],"pool");
 pid_t child=fork();
 if(child<0)return 49;
 if(!child)_exit(fallback());
 int status;
 if(waitpid(child,&status,0)!=child||!WIFEXITED(status))return 50;
 if(WEXITSTATUS(status))return WEXITSTATUS(status);
 int rc=aligned_page(reuse);
 if(rc)return rc;
 const size_t sizes[]={4376,16384,32768,65536,131072};
 const unsigned depths[]={64,64,32,8,4};
 for(unsigned i=0;i<5;i++){
  size_t n=sizes[i];unsigned char *a=malloc(n),*b=malloc(n);
  if(!a||!b||a==b||((uintptr_t)a&15))return 1;
  memset(a,0xba,n);memset(b,0xcb,n);
  uintptr_t old=(uintptr_t)a,other=(uintptr_t)b;
  // Fill the row, then check that one more mapping really leaves it.
  unsigned char *extra[63];
  for(unsigned j=1;j<depths[i];j++){
   extra[j-1]=malloc(n);
   if(!extra[j-1])return 51;
  }
  free(a);
  for(unsigned j=1;j<depths[i];j++){
   uintptr_t addr=(uintptr_t)extra[j-1];
   free(extra[j-1]);
   if(mapped(addr)!=reuse)return 52;
  }
  free(b);
  if(mapped(old)!=reuse||mapped(other)!=0)return 2;
  a=calloc(1,n);
  if(!a||(reuse&&(uintptr_t)a==old))return 3;
  for(size_t j=0;j<n;j++)if(a[j])return 4;
  free(a);
  a=malloc(n+1);
  if(!a||(reuse&&(uintptr_t)a!=old))return 5;
  a[0]=11;a[n-1]=12;
  unsigned char *c=realloc(a,n*2+1);
  if(!c||c[0]!=11||c[n-1]!=12)return 6;
  free(c);
  void *aligned=NULL;
  if(posix_memalign(&aligned,4096,n)||!aligned||((uintptr_t)aligned&4095))return 7;
  free(aligned);
 }
 // Requests needing three or four pages can share the five-page drawer.
 unsigned char *p=malloc(8192);
 if(!p)return 21;
 memset(p,0xab,8192);
 uintptr_t medium=(uintptr_t)p;
 free(p);
 if(mapped(medium)!=reuse)return 22;
 p=calloc(1,8192);
 if(!p||(reuse&&(uintptr_t)p==medium))return 23;
 for(size_t i=0;i<8192;i++)if(p[i])return 24;
 free(p);
 p=malloc(12288);
 if(!p||(reuse&&(uintptr_t)p!=medium))return 25;
 p[12287]=1;
 free(p);
 // Leave just one cached mapping for fork: the child can start on another lane.
 void *held[63];
 for(unsigned i=0;i<63;i++)if(!(held[i]=malloc(4376)))return 53;
 p=malloc(4376);
 if(!p)return 8;
 uintptr_t known=(uintptr_t)p;
 free(p);
 if(mapped(known)!=reuse)return 20;
 child=fork();
 if(child<0)return 9;
 if(child==0){
    unsigned char *q=malloc(4376);
    if(!q||(reuse&&(uintptr_t)q!=known))_exit(10);
    q[0]=34;free(q);_exit(0);
 }
 if(waitpid(child,&status,0)!=child||!WIFEXITED(status)||WEXITSTATUS(status))return 11;
 p=malloc(4376);
 if(!p||(reuse&&(uintptr_t)p!=known))return 12;
 free(p);
 for(unsigned i=0;i<63;i++)free(held[i]);
 if(pthread_barrier_init(&barrier,NULL,4))return 17;
 pthread_t ids[4]; unsigned char tags[]={81,82,83,84};
 for(unsigned i=0;i<4;i++)if(pthread_create(ids+i,NULL,rotate,tags+i))return 13;
 for(unsigned i=0;i<4;i++){void *r;if(pthread_join(ids[i],&r)||r)return 14;}
 if(pthread_barrier_destroy(&barrier))return 18;
 child=fork();
 if(child<0)return 15;
 if(child==0)_exit(pressure());
 if(waitpid(child,&status,0)!=child||!WIFEXITED(status)||WEXITSTATUS(status))return 16;
 return 0;
}
