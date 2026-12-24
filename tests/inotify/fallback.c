#define _GNU_SOURCE
#include <errno.h>
#include <fcntl.h>
#include <stdint.h>
#include <stdio.h>
#include <sys/inotify.h>
#include <sys/syscall.h>
#include <unistd.h>
static unsigned modern,old,bad;
static int modern_e=ENOSYS,old_e;
uint64_t __velc_inotify_fixture_sys(uint64_t n,uint64_t a,uint64_t b,uint64_t c){
 if(n==SYS_inotify_init1){++modern;if(b || c || (a!=0 && a!=IN_NONBLOCK))++bad;return (uint64_t)(-(long)modern_e);}
 if(n==SYS_inotify_init){
  ++old;if(a||b||c)++bad;
  if(old_e)return (uint64_t)(-(long)old_e);
  int save=errno;
  long r=syscall(SYS_inotify_init);
  long out=r<0?-errno:r;
  errno=save;
  return (uint64_t)out;
 }
 ++bad;return (uint64_t)(-(long)ENOSYS);
}
#define K(x) do{if(!(x)){fprintf(stderr,"line %d errno %d modern %u old %u bad %u\n",__LINE__,errno,modern,old,bad);return 1;}}while(0)
int main(void){
 errno=ENOSPC;
 int fd=inotify_init();
 K(fd>=0 && errno==ENOSPC && close(fd)==0 && modern==1 && old==1 && bad==0);
 fd=inotify_init1(0);
 K(fd>=0 && close(fd)==0 && modern==2 && old==2 && bad==0);
 K(inotify_init1(IN_NONBLOCK)==-1 && errno==ENOSYS && modern==3 && old==2);
 modern_e=EINVAL;
 K(inotify_init1(0)==-1 && errno==EINVAL && modern==4 && old==2);
 modern_e=ENOSYS;old_e=EMFILE;
 K(inotify_init1(0)==-1 && errno==EMFILE && modern==5 && old==3 && bad==0);
 puts("controlled ENOSYS: actual legacy init only with zero flags, and legacy failure preserved");
 return 83;
}
