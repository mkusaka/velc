#define _GNU_SOURCE
#include <errno.h>
#include <fcntl.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <sys/inotify.h>
#include <sys/stat.h>
#include <unistd.h>
#define K(x) do{if(!(x)){fprintf(stderr,"line %d errno %d\n",__LINE__,errno);return 1;}}while(0)
struct obs { uint32_t mask;const char *name; };
static int check_events(int fd,int wd,const struct obs *rows,size_t count,int rename_pair) {
 unsigned char buf[4096];
 ssize_t n=read(fd,buf,sizeof buf);K(n>0);
 size_t off=0,j=0;uint32_t before=0,after=0;
 while(off<(size_t)n){
  K(j<count && (size_t)n-off>=sizeof(struct inotify_event));
  struct inotify_event e;memcpy(&e,buf+off,sizeof e);off+=sizeof e;
  K(e.wd==wd && e.mask==rows[j].mask && e.len<=(size_t)n-off);
  if(rows[j].name){K(e.len>0 && memchr(buf+off,0,e.len)!=0 && !strcmp((char*)buf+off,rows[j].name));}
  else K(e.len==0);
  if(e.mask==IN_MOVED_FROM)before=e.cookie;
  else if(e.mask==IN_MOVED_TO)after=e.cookie;
  else K(e.cookie==0);
  off+=e.len;++j;
 }
 K(j==count && off==(size_t)n);
 if(rename_pair) K(before!=0 && before==after);
 errno=0;K(read(fd,buf,sizeof buf)==-1 && errno==EAGAIN);
 return 0;
}
int main(void){
 _Static_assert(sizeof(struct inotify_event)==16 && _Alignof(struct inotify_event)==4,"inotify LP64");
 errno=0;K(inotify_init1(-1)==-1 && errno==EINVAL);
 int fd=inotify_init();
 K(fd>=0 && !(fcntl(fd,F_GETFD)&FD_CLOEXEC) && !(fcntl(fd,F_GETFL)&O_NONBLOCK) && close(fd)==0);
 fd=inotify_init1(IN_NONBLOCK|IN_CLOEXEC);
 K(fd>=0 && (fcntl(fd,F_GETFD)&FD_CLOEXEC) && (fcntl(fd,F_GETFL)&O_NONBLOCK));
 K(mkdir("owned-watch",0700)==0 && mkdir("owned-auto",0700)==0);
 errno=0;K(inotify_add_watch(-1,"owned-watch",IN_OPEN)==-1 && errno==EBADF);
 errno=0;K(inotify_add_watch(fd,"owned-missing",IN_OPEN)==-1 && errno==ENOENT);
 errno=0;K(inotify_rm_watch(-1,0)==-1 && errno==EBADF);
 const uint32_t keep=IN_CREATE|IN_MOVED_FROM|IN_MOVED_TO|IN_DELETE;
 int wd=inotify_add_watch(fd,"owned-watch",IN_OPEN|IN_ONLYDIR);
 K(wd>=0 && inotify_add_watch(fd,"owned-watch",keep)==wd && inotify_add_watch(fd,"owned-watch",IN_MASK_ADD|IN_ATTRIB)==wd);
 errno=0;K(inotify_add_watch(fd,"owned-watch",IN_MASK_CREATE|IN_ATTRIB)==-1 && errno==EEXIST);
 int f=open("owned-watch/a",O_WRONLY|O_CREAT|O_EXCL,0600);
 K(f>=0 && write(f,"a",1)==1 && close(f)==0);
 errno=0;K(inotify_add_watch(fd,"owned-watch/a",IN_ONLYDIR|IN_OPEN)==-1 && errno==ENOTDIR);
 K(rename("owned-watch/a","owned-watch/b")==0 && chmod("owned-watch/b",0400)==0 && unlink("owned-watch/b")==0);
 K(inotify_rm_watch(fd,wd)==0);
 const struct obs expected[]={{IN_CREATE,"a"},{IN_MOVED_FROM,"a"},{IN_MOVED_TO,"b"},{IN_ATTRIB,"b"},{IN_DELETE,"b"},{IN_IGNORED,0}};
 K(check_events(fd,wd,expected,sizeof expected/sizeof *expected,1)==0);
 errno=0;K(inotify_rm_watch(fd,wd)==-1 && errno==EINVAL);
 wd=inotify_add_watch(fd,"owned-auto",IN_DELETE_SELF|IN_ONLYDIR);
 K(wd>=0 && rmdir("owned-auto")==0);
 const struct obs auto_rows[]={{IN_DELETE_SELF,0},{IN_IGNORED,0}};
 K(check_events(fd,wd,auto_rows,sizeof auto_rows/sizeof *auto_rows,0)==0);
 errno=0;K(inotify_rm_watch(fd,wd)==-1 && errno==EINVAL);
 K(close(fd)==0 && rmdir("owned-watch")==0);
 puts("owned inotify watches: flags, mask replace/add, move pair, explicit and automatic removal");
 return 82;
}
