#define _GNU_SOURCE
#include <errno.h>
#include <fcntl.h>
#include <stdio.h>
#include <poll.h>
#include <stdlib.h>
#include <string.h>
#include <sys/ioctl.h>
#include <sys/stat.h>
#include <time.h>
#include <unistd.h>
#include "pty-marker.h"

static void check(int pass,const char *label){
  if(!pass){dprintf(2,"%s: errno=%d\n",label,errno);_Exit(3);}
}
static int current(int fd) {
  int n=-9;
  check(ioctl(fd,FIONREAD,&n)==0,"FIONREAD");
  return n;
}
static long bytes(FILE *f) {
  struct stat s;
  check(fstat(fileno(f),&s)==0,"fstat");
  return (long)s.st_size;
}
static void on_exit_line(void){fputs("callback",stdout);}
static void stdout_pipe(void){
  int p[2], keep=dup(1);
  check(keep>=0 && pipe(p)==0,"isolated stdout pipe");
  check(dup2(p[1],1)==1 && close(p[1])==0,"move fixture stdout descriptor");
  check(fputs("first",stdout)>=0,"first stdout bytes");
  dprintf(keep,"stdout fragment %d\n",current(p[0]));
  check(fputs("\n",stdout)>=0,"first stdout newline");
  dprintf(keep,"stdout first newline %d\n",current(p[0]));
  check(fputs("second\n",stdout)>=0,"second stdout newline");
  dprintf(keep,"stdout second newline %d\n",current(p[0]));
  check(fflush(stdout)==0,"explicit stdout flush");
  dprintf(keep,"stdout flushed %d\n",current(p[0]));
  check(dup2(keep,1)==1 && close(keep)==0 && close(p[0])==0,"restore fixture stdout");
}
static void stdin_pipe(void){
  int p[2], keep=dup(0);
  check(keep>=0&&pipe(p)==0,"isolated stdin pipe");
  check(write(p[1],"0123456789",10)==10 && close(p[1])==0,"feed fixture");
  check(dup2(p[0],0)==0 && close(p[0])==0,"move fixture stdin descriptor");
  int value=fgetc(stdin);
  dprintf(1,"stdin read ahead %c %d\n",value,current(0));
  for(int i=1;i<10;i++){check(fgetc(stdin)=='0'+i,"ordered stdin bytes");}
  check(dup2(keep,0)==0&&close(keep)==0,"restore fixture stdin");
}
static void stderr_pipe(void){
  int p[2], keep=dup(2);
  check(keep>=0&&pipe(p)==0&&dup2(p[1],2)==2&&close(p[1])==0,"isolated stderr pipe");
  check(fputs("std-error",stderr)>=0,"stderr fragment");
  dprintf(1,"stderr fragment %d\n",current(p[0]));
  check(dup2(keep,2)==2 && close(keep)==0&&close(p[0])==0,"restore fixture stderr");
}
static void default_file(const char *name){
  int fd=open(name,O_CREAT|O_EXCL|O_WRONLY|O_CLOEXEC,0600);
  check(fd>=0 && close(fd)==0,"exclusive fixture open");
  FILE *f=fopen(name,"r+");
  check(f!=NULL,"fopen");
  char a[1024];memset(a,'X',sizeof a);
  check(fwrite(a,sizeof a,1,f)==1,"write exact default cap");
  dprintf(1,"file capacity %ld %ld\n",bytes(f),ftell(f));
  check(fputc('Y',f)=='Y',"next byte makes room");
  dprintf(1,"file overflow %ld %ld\n",bytes(f),ftell(f));
  check(fseek(f,0,SEEK_SET)==0 && fgetc(f)=='X',"reopen position");
  off_t raw=lseek(fileno(f),0,SEEK_CUR);
  dprintf(1,"file read ahead %ld %ld\n",(long)raw,ftell(f));
  check(fseek(f,0,SEEK_SET)==0 && fread(a,1,1024,f)==1024,"read exact default cap");
  raw=lseek(fileno(f),0,SEEK_CUR);
  dprintf(1,"file fread read ahead %ld %ld\n",(long)raw,ftell(f));
  check(fgetc(f)=='Y'&&fgetc(f)==EOF,"last cached byte");
  check(fclose(f)==0 && unlink(name)==0,"retire owned file");
}
static void default_fdopen(void){
  int p[2];check(pipe(p)==0,"fdopen pipe");
  FILE *f=fdopen(p[1],"w");check(f!=NULL,"fdopen");
  check(fputs("z\n",f)>=0,"fdopen small line");
  dprintf(1,"fdopen pipe line %d\n",current(p[0]));
  check(fclose(f)==0,"fdopen final flush");
  dprintf(1,"fdopen pipe closed %d\n",current(p[0]));
  check(close(p[0])==0,"fdopen owned read descriptor");
}
/* The bytes that come within two seconds: up to `most`.
 * A terminal hands on one write in parts, so one poll and one read can miss some. */
static size_t arrive(int fd,unsigned char *to,size_t most) {
  struct timespec from,now;
  check(clock_gettime(CLOCK_MONOTONIC,&from)==0,"clock");
  size_t got=0;
  while(got<most) {
    check(clock_gettime(CLOCK_MONOTONIC,&now)==0,"clock");
    long left=2000-(now.tv_sec-from.tv_sec)*1000-(now.tv_nsec-from.tv_nsec)/1000000;
    struct pollfd ready={.fd=fd,.events=POLLIN};
    int state=left>0?poll(&ready,1,(int)left):0;
    if(state<0&&errno==EINTR)continue;
    check(state>=0,"terminal poll");
    if(state==0)break;
    ssize_t n=read(fd,to+got,most-got);
    if(n<0&&errno==EINTR)continue;
    check(n>0,"terminal read");
    got+=(size_t)n;
  }
  return got;
}
static void terminal(const char *mode) {
  int root=open("/dev/ptmx",O_RDWR|O_NOCTTY|O_CLOEXEC);
  check(root>=0,"open private PTY");
  int id=-1, unlock=0;
  check(ioctl(root,TIOCSPTLCK,&unlock)==0 && ioctl(root,TIOCGPTN,&id)==0,"private PTY setup");
  char path[40];
  check(snprintf(path,sizeof path,"/dev/pts/%d",id)>0,"private PTY name");
  int slave=open(path,O_RDWR|O_NOCTTY|O_CLOEXEC);
  check(slave>=0,"open own terminal slave");
  FILE *f=fdopen(slave,"w");check(f!=NULL,"fdopen private PTY");
  check(fputs("terminal",f)>=0,"terminal fragment");
  dprintf(1,"fdopen terminal fragment %d\n",current(root));
  check(fputs("\n",f)>=0,"terminal newline");
  unsigned char bytes_[PTY_MARKER], marker[PTY_MARKER];
  size_t n=arrive(root,bytes_,10);
  check(n==10&&memcmp(bytes_,"terminal\r\n",10)==0,"terminal flushed newline");
  puts("fdopen terminal newline 10");
  int keep=dup(slave);
  check(keep>=0,"keep terminal open across fclose");
  check(fclose(f)==0,"close private terminal");
  if(!strcmp(mode,"extra"))check(write(keep,"ENDjunk",7)==7,"inject extra output");
  if(!strcmp(mode,"split"))check(write(keep,"END",3)==3&&write(keep,"junk",4)==4,"inject split output");
  pty_marker(marker);
  check(write(keep,marker,sizeof marker)==sizeof marker,"mark terminal output");
  check(arrive(root,bytes_,sizeof marker)==sizeof marker&&!memcmp(bytes_,marker,sizeof marker),"nothing behind the newline");
  check(close(keep)==0,"close terminal slave");
  check(close(root)==0,"close other terminal end");
}
int main(int argc,char **argv){
  if(argc==2&&strcmp(argv[1],"normal")==0){
    check(atexit(on_exit_line)==0,"register before stdio");
    fputs("buffered-",stdout);
    return 0;
  }
  if(argc==2&&strcmp(argv[1],"immediate")==0){fputs("discard",stdout);_Exit(42);}
#ifndef VELC_TEST_NO_QUICK_EXIT
  if(argc==2&&strcmp(argv[1],"quick")==0){fputs("discard",stdout);quick_exit(43);}
#endif
  if(argc==3&&strcmp(argv[1],"reopen")==0){
    int fd=open(argv[2],O_CREAT|O_EXCL|O_WRONLY|O_CLOEXEC,0600);
    check(fd>=0&&close(fd)==0,"exclusive reopen fixture");
    check(freopen(argv[2],"w",stdout)==stdout,"reopen stdout");
    check(fputs("first\n",stdout)>=0&&bytes(stdout)==6,"first reopened line");
    check(fputs("second\n",stdout)>=0&&bytes(stdout)==13,"second reopened line");
    check(fclose(stdout)==0&&unlink(argv[2])==0,"remove reopen fixture");
    return 0;
  }
  if(argc==2&&(!strcmp(argv[1],"extra")||!strcmp(argv[1],"split"))){terminal(argv[1]);return 0;}
  check(argc==3,"fixture arguments");
  stdout_pipe();stdin_pipe();stderr_pipe();default_file(argv[2]);default_fdopen();terminal(argv[1]);
  return 0;
}
