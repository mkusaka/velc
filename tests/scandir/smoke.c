#define _GNU_SOURCE
#include <dirent.h>
#include <errno.h>
#include <fcntl.h>
#include <stdio.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>
static unsigned long long digest=1469598103934665603ull;
static unsigned calls, track,fail, alloccalls, comparisons;
static void *live[700];
#ifdef FAULT
static unsigned inside;
void *__real_calloc(size_t,size_t);
void *__real_malloc(size_t);
void *__real_realloc(void*,size_t);
void __real_free(void*);
static int take(void *p,int add) {if(!p)return -1;for(int i=0;i<700;i++)if((add&&!live[i])||(!add&&live[i]==p)){live[i]=add?p:0;return i;}return -1;}
void *__wrap_calloc(size_t n,size_t k){
 if(inside)return __real_calloc(n,k);
 if(track&&++alloccalls==fail){errno=ENOMEM;return 0;}
 ++inside;void*p=__real_calloc(n,k);--inside;
 if(track&&p&&take(p,1)<0)_exit(60);
 return p;
}
void *__wrap_malloc(size_t n){
 if(inside)return __real_malloc(n);
 if(track&&++alloccalls==fail){errno=ENOMEM;return 0;}
 ++inside;void*p=__real_malloc(n);--inside;
 if(track&&p&&take(p,1)<0)_exit(61);
 return p;
}
void *__wrap_realloc(void*p,size_t n){
 if(inside)return __real_realloc(p,n);
 if(track&&++alloccalls==fail){errno=ENOMEM;return 0;}
 int i=track?take(p,0):-1;
 ++inside;void*q=__real_realloc(p,n);--inside;
 if(track&&q&&take(q,1)<0)_exit(62);
 if(!q&&i>=0)live[i]=p;
 return q;
}
void __wrap_free(void *p){
 if(!inside&&track)take(p,0);
 ++inside;__real_free(p);--inside;
}
#endif
static int selected(const struct dirent *e){++calls;errno=EINTR;return e->d_name[0]=='n';}
static int selected_negative(const struct dirent *e){++calls;errno=EINTR;return e->d_name[0]=='n'?-3:0;}
static int compared(const struct dirent **a,const struct dirent **b){int r=alphasort(a,b);++comparisons;errno=EAGAIN;return r;}
static int none(const struct dirent *e){(void)e;errno=EINVAL;return 0;}
static void absorb(unsigned v){digest=(digest^v)*1099511628211ULL;}
static unsigned check_live(void){unsigned n=0;for(unsigned i=0;i<700;i++)n+=!!live[i];return n;}
int main(int argc,char **argv){
 if(argc!=2)return 2;
 struct dirent**a=(void*)(uintptr_t)8;
 errno=EINTR;if(scandir("missing-dir-that-should-not-exist",&a,0,0)!=-1||errno!=ENOENT||a!=(void*)(uintptr_t)8)return 3;
 errno=EDOM;if(scandir(argv[1],&a,none,alphasort)!=0||a!=0||errno!=EDOM)return 4;
 for(int v=0;v<2;v++){
  int(*cmp)(const struct dirent**,const struct dirent**)=v?versionsort:alphasort;
  calls=0;errno=EDOM;int n=scandir(argv[1],&a,selected,cmp);
  if(n!=260||!a||calls!=264||errno!=EDOM)return 5;
  for(int i=0;i<n;i++){
    const struct dirent*e=a[i];
    if(!e||e->d_name[0]!='n'||e->d_reclen<=19+strlen(e->d_name))return 6;
    if(i&&cmp((const struct dirent**)&a[i-1],&e)>0)return 7;
    absorb(e->d_type); for(const char*p=e->d_name;*p;p++)absorb((unsigned char)*p);
  }
  for(int i=0;i<n;i++)free(a[i]);
  free(a);
 }
 calls=0;comparisons=0;errno=EDOM;
 int got=scandir(argv[1],&a,selected_negative,compared);
 if(got!=260||calls!=264||comparisons==0||errno!=EAGAIN)return 14;
 for(int i=0;i<got;i++){if(a[i]->d_name[0]!='n')return 15;free(a[i]);}
 free(a);
 unsigned char buf[4096];int fd=open(argv[1],O_RDONLY|O_DIRECTORY);
 if(fd<0)return 8;
 errno=0;if(posix_getdents(fd,buf,sizeof buf,1)!=-1||errno!=EOPNOTSUPP)return 9;
 unsigned records=0;ssize_t r;
 while((r=posix_getdents(fd,buf,sizeof buf,0))>0){
  size_t pos=0;
  while(pos<(size_t)r){unsigned short z;memcpy(&z,buf+pos+16,2);if(z<20||z>(size_t)r-pos)return 10;pos+=z;records++;}
 }
 close(fd);if(r!=0||records!=264)return 11;
 errno=0;if(posix_getdents(-1,buf,sizeof buf,0)!=-1||errno!=EBADF)return 12;
#ifdef FAULT
 /* One calloc (DIR), nine vector growths, and 260 per-entry copies. */
 const unsigned all=270;
 int probe=open(argv[1],O_RDONLY|O_DIRECTORY);
 if(probe<0||close(probe))return 18;
 for(unsigned k=1;k<=all;k++){
  alloccalls=0;fail=k;track=1;comparisons=0;a=(void*)(uintptr_t)8;
  int n=scandir(argv[1],&a,selected_negative,compared);track=0;
  if(n!=-1||errno!=ENOMEM||a!=(void*)(uintptr_t)8||check_live()!=0||alloccalls!=k||comparisons!=0){fprintf(stderr,"failure k=%u got=%d errno=%d live=%u calls=%u compares=%u\n",k,n,errno,check_live(),alloccalls,comparisons);return 13;}
  int reused=open(argv[1],O_RDONLY|O_DIRECTORY);
  if(reused!=probe||close(reused))return 19;
 }
 alloccalls=0;fail=0;track=1;
 int n=scandir(argv[1],&a,selected_negative,compared);
 unsigned transferred=check_live();
 if(n!=260||alloccalls!=all||transferred!=261||errno!=EAGAIN)return 16;
 for(int i=0;i<n;i++)free(a[i]);
 free(a);
 if(check_live()!=0)return 17;
 fprintf(stderr,"scandir allocation failures checked=%u; successful transfers=%u\n",all,transferred);
 track=0;
#else
 (void)check_live;(void)alloccalls;(void)fail;(void)track;
#endif
 printf("directory scan 260/264 %016llx\n",digest);return 0;
}
