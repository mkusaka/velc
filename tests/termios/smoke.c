#define _GNU_SOURCE
#include <errno.h>
#include <fcntl.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <termios.h>
#include <pty.h>
#include <sys/ioctl.h>
#include <sys/wait.h>
#include <unistd.h>
#include <stddef.h>
#define C(x,n) do{if(!(x))return n;}while(0)
_Static_assert(sizeof(struct termios)==60 && _Alignof(struct termios)==4 && offsetof(struct termios,c_cc)==17,"LP64 ABI");
_Static_assert(sizeof(struct winsize)==8 && NCCS==32,"win ABI");
static uint64_t hash=14695981039346656037ULL;
static void push(uint32_t c){hash^=c;hash*=1099511628211ULL;}
int main(void){
 for(unsigned mode=0;mode<3;++mode)
  for(uint32_t i=0;i<0x10020u;++i){
   struct termios t;memset(&t,0x9d,sizeof(t));t.c_cflag=0xfedcba98;
   uint32_t spd=i<0x10000u ? i : 1u<<(i-0x10000u);
   errno=177;
   int r=mode==0?cfsetospeed(&t,spd):mode==1?cfsetispeed(&t,spd):cfsetspeed(&t,spd);
   if(spd&~CBAUD) C(r==-1 && errno==EINVAL && t.c_cflag==0xfedcba98,101);
   else C(r==0 && errno==177,102);
   push(r);push(errno);push(t.c_cflag);push(cfgetospeed(&t));push(cfgetispeed(&t));
  }
 for(unsigned bit=0;bit<32;++bit){
  struct termios t;memset(&t,0xa7,sizeof(t));
  t.c_iflag=t.c_oflag=t.c_cflag=t.c_lflag=1u<<bit;
  cfmakeraw(&t);
  for(unsigned j=0;j<sizeof(t);++j)push(((unsigned char *)&t)[j]);
 }
 int m=posix_openpt(O_RDWR|O_NOCTTY|O_CLOEXEC),s;
 errno=179;
 C(m>=0 && grantpt(m)==0 && errno==179 && unlockpt(m)==0,103);
 char name[32],tiny[4]="abc";
 errno=178;
 C(ptsname_r(m,tiny,sizeof(tiny))==ERANGE && !strcmp(tiny,"/de") && errno==178,104);
 C(ptsname_r(-1,name,sizeof(name))==EBADF && errno==178 &&
   ptsname_r(m,0,100)==ERANGE && errno==178,105);
 C(ptsname_r(m,name,sizeof(name))==0 && !strncmp(name,"/dev/pts/",9) && !strcmp(ptsname(m),name),106);
 C(ptsname(-1)==0 && errno==EBADF,107);
 s=open(name,O_RDWR|O_NOCTTY|O_CLOEXEC);
 C(s>=0,108);
 struct termios t;memset(&t,0x53,sizeof(t));C(tcgetattr(s,&t)==0,109);
 for(unsigned b=36;b<sizeof(t);++b)C(((unsigned char *)&t)[b]==0x53,110);
 cfmakeraw(&t);C(cfsetspeed(&t,B9600)==0 && tcsetattr(s,TCSANOW,&t)==0,111);
 C(tcsetattr(s,-1,&t)==-1 && errno==EINVAL && tcsetattr(s,3,&t)==-1 && errno==EINVAL,112);
 C(tcgetattr(s,&t)==0 && cfgetospeed(&t)==B9600 && (t.c_lflag&ICANON)==0,113);
 C(tcsetattr(s,TCSADRAIN,&t)==0 && tcsetattr(s,TCSAFLUSH,&t)==0,114);
 struct winsize win={.ws_row=18,.ws_col=71,.ws_xpixel=25,.ws_ypixel=44},test;
 C(tcsetwinsize(s,&win)==0 && tcgetwinsize(m,&test)==0 && !memcmp(&test,&win,8),115);
 C(tcflow(s,TCOOFF)==0 && tcflow(s,TCOON)==0 && tcflush(s,TCIOFLUSH)==0 && tcdrain(s)==0 && tcsendbreak(s,987)==0,116);
 C(tcgetsid(s)==-1 && errno==ENOTTY,117);
 C(close(m)==0 && close(s)==0,118);
 C(openpty(&m,&s,name,0,&win)==0 && tcgetwinsize(s,&test)==0 && !memcmp(&test,&win,8),119);
 C(close(m)==0 && close(s)==0,120);
 pid_t p=forkpty(&m,name,0,&win);
 C(p>=0,121);
 if(!p){
  pid_t sid=tcgetsid(0),pg=tcgetpgrp(0);
  if(sid<=0 || sid!=getpid() || pg!=getpgrp() || tcsetpgrp(0,pg)!=0) _exit(122);
  if(write(1,"velc-private-pty",16)!=16) _exit(123);
  _exit(55);
 }
 char msg[32];ssize_t n=read(m,msg,sizeof(msg));
 int status=0;
 C(n==16 && !memcmp(msg,"velc-private-pty",16),124);
 C(waitpid(p,&status,0)==p && WIFEXITED(status) && WEXITSTATUS(status)==55,125);
 C(close(m)==0,126);
 printf("%016llx\n",(unsigned long long)hash);
 return 55;
}
