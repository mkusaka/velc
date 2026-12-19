#define _GNU_SOURCE 1
#include <dlfcn.h>
#include <link.h>
#include <string.h>
#include <stdio.h>
#include <unistd.h>
#include <sys/stat.h>
typedef int (*fn)(void);
static char initlog[20];static unsigned count;
void record_init(int x){if(count<sizeof(initlog)-1) initlog[count++]=(char)('0'+x);}
void record_fini(int x){char c=(char)('0'+x);(void)write(1,&c,1);}
static int loaded(struct dl_phdr_info *i,size_t n,void *q){(void)n;if(strstr(i->dlpi_name,"/level-"))++*(unsigned *)q;return 0;}
static int count_is(unsigned n){unsigned got=0;return !dl_iterate_phdr(loaded,&got)&&got==n&&count==n;}
int main(int argc,char **argv){
 if(argc!=5)return 20;
 int n=argv[2][0]-'0', pre=argv[3][0]-'0', refuse=argv[4][0]-'0';
 if(n<1||n>9||pre<0||pre>=n||!count_is(0))return 21;
 char path[1024], symbol[32];void *h;
 if(pre){if(snprintf(path,sizeof path,"%s/level-%d.so",argv[1],pre-1)<=0 || !dlopen(path,RTLD_NOW|RTLD_LOCAL) || !count_is((unsigned)pre))return 22;}
 if(snprintf(path,sizeof path,"%s/level-%d.so",argv[1],n-1)<=0)return 23;
 h=dlopen(path,RTLD_NOW|RTLD_LOCAL);
 if(refuse){if(h || !dlerror() || !count_is((unsigned)pre))return 33;(void)write(1,"refused:",8);return 0;}
 if(!h || !count_is((unsigned)n))return 24;
 for(int i=0;i<n;i++){
  if(initlog[i]!=(char)('0'+i))return 25;
  if(snprintf(symbol,sizeof symbol,"level_value_%d",i)<=0)return 29;
  fn call=(fn)dlsym(h,symbol);Dl_info info;struct stat a,b;
  if(!call || call()!=3+4*i || !dladdr((void*)call,&info))return 26;
  if(snprintf(path,sizeof path,"%s/level-%d.so",argv[1],i)<=0 || stat(path,&a)||stat(info.dli_fname,&b)||a.st_dev!=b.st_dev||a.st_ino!=b.st_ino)return 27;
  if(dlsym(RTLD_DEFAULT,symbol)||!dlerror())return 28;
 }
 if(snprintf(path,sizeof path,"%s/level-%d.so",argv[1],n-1)<=0||dlclose(h)||!dlopen(path,RTLD_NOW|RTLD_GLOBAL)||!count_is((unsigned)n))return 30;
 for(int i=0;i<n;i++){if(snprintf(symbol,sizeof symbol,"level_value_%d",i)<=0 || !dlsym(RTLD_DEFAULT,symbol))return 31;}
 if(write(1,initlog,count)!=(ssize_t)count||write(1,":",1)!=1)return 32;
 return 0;
}
