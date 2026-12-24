#define _GNU_SOURCE 1
#include <assert.h>
#include <errno.h>
#include <fcntl.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <sys/stat.h>
#include <sys/syscall.h>
#include <unistd.h>
static unsigned checked;
#define T(x) do { if (!(x)) {fprintf(stderr,"rename contract line %d errno %d\n",__LINE__,errno);return 1;} ++checked; }while(0)
struct insn {uint16_t op;uint8_t jt,jf;uint32_t value;};
struct program {uint16_t len;struct insn *insns;};
static int deny_one(unsigned which){
 /* Child-local error-only filter. No new privileges, never relaxes a host control. */
 struct insn ops[]={{0x20,0,0,0},{0x15,0,1,which},{0x06,0,0,0x00050000U|ENOSYS},{0x06,0,0,0x7fff0000U}};
 struct program p={4,ops};
 return syscall(157,38L,1L,0L,0L,0L)||syscall(157,22L,2L,&p,0L,0L);
}
static int put(int d,const char *s,char ch){
 int fd=openat(d,s,O_RDWR|O_CREAT|O_EXCL,0600);assert(fd>=0);assert(write(fd,&ch,1)==1);return fd;
}
static char get(int d,const char *s){
 char c=0;int fd=openat(d,s,O_RDONLY);assert(fd>=0);assert(read(fd,&c,1)==1);assert(!close(fd));return c;
}
static ino_t ino(int fd){struct stat s;assert(!fstat(fd,&s));return s.st_ino;}
static ino_t path_ino(int dir,const char *p){struct stat s;assert(!fstatat(dir,p,&s,AT_SYMLINK_NOFOLLOW));return s.st_ino;}
int main(int ac,char **av){
 T(ac==2);T(!mkdir("left",0700));T(!mkdir("right",0700));
 int l=open("left",O_RDONLY|O_DIRECTORY),r=open("right",O_RDONLY|O_DIRECTORY);T(l>=0&&r>=0);
 int a=put(l,"a",'A'),b=put(r,"b",'B');
 if(!strcmp(av[1],"old")||!strcmp(av[1],"new")){
  int old=!strcmp(av[1],"old");T(!deny_one(old?264U:316U));errno=81;
  int rc=renameat2(l,"a",l,"c",0);T(old?(rc==-1&&errno==ENOSYS):(rc==0&&errno==81));
  const char *src=old?"a":"c";errno=82;rc=renameat2(l,src,r,"d",RENAME_NOREPLACE);
  T(old?(rc==0&&errno==82):(rc==-1&&errno==ENOSYS));
  T(ino(a)==(old?path_ino(r,"d"):path_ino(l,"c")));T(get(r,"b")=='B');
 }else{
  T(!strcmp(av[1],"real"));errno=73;T(!renameat2(l,"a",r,"moved",RENAME_NOREPLACE));T(errno==73);T(path_ino(r,"moved")==ino(a));T(get(r,"moved")=='A');
  errno=0;T(renameat2(r,"moved",r,"b",RENAME_NOREPLACE)==-1&&errno==EEXIST);T(path_ino(r,"b")==ino(b));T(get(r,"moved")=='A');
  T(!renameat2(r,"moved",r,"b",RENAME_EXCHANGE));T(path_ino(r,"b")==ino(a));T(path_ino(r,"moved")==ino(b));T(get(r,"moved")=='B'&&get(r,"b")=='A');
  errno=0;T(renameat2(r,"b",r,"absent",RENAME_EXCHANGE)==-1&&errno==ENOENT);
  errno=0;T(renameat2(r,"b",r,"moved",RENAME_NOREPLACE|RENAME_EXCHANGE)==-1&&errno==EINVAL);
  errno=0;T(renameat2(r,"b",r,"moved",0x80000000U)==-1&&errno==EINVAL);
  errno=0;T(renameat2(-1,"b",r,"x",0)==-1&&errno==EBADF);
  T(!symlinkat("missing",l,"s"));ino_t si=path_ino(l,"s");
  T(!renameat2(l,"s",r,"b",RENAME_EXCHANGE));T(path_ino(r,"b")==si&&path_ino(l,"s")==ino(a));
  T(!renameat2(AT_FDCWD,"left/s",r,"moved",0));T(get(r,"moved")=='A');T(path_ino(r,"moved")==ino(a));
  T(!mkdirat(l,"empty",0700));T(!renameat2(l,"empty",r,"renamed",RENAME_NOREPLACE));
  struct stat meta;T(!fstatat(r,"renamed",&meta,0)&&S_ISDIR(meta.st_mode));
 }
 T(!close(a));T(!close(b));T(!close(l));T(!close(r));printf("rename-%s checked=%u\n",av[1],checked);return 0;
}
