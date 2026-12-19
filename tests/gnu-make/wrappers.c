#define _GNU_SOURCE
#include <errno.h>
#include <fcntl.h>
#include <limits.h>
#include <locale.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>
#define K(x) do{if(!(x)){fprintf(stderr,"wrapper line %d errno %d\n",__LINE__,errno);return 1;}}while(0)
int main(void){
 K(unsetenv("LOGNAME")==0 && getlogin()==0);
 K(setenv("LOGNAME","velc_fixture_user",1)==0 && getlogin()!=0 && !strcmp(getlogin(),"velc_fixture_user"));
 K(setenv("LOGNAME","",1)==0 && getlogin()!=0 && !*getlogin());
 double a[4]={-1,-2,-3,-4};
 errno=ENXIO;
 K(getloadavg(0,-1)==-1 && errno==ENXIO && getloadavg(0,0)==0 && errno==ENXIO);
 K(getloadavg(a,1)==1 && errno==ENXIO && a[0]>=0 && a[0]<1e12 && a[1]==-2);
 K(getloadavg(a,4)==3 && errno==ENXIO && a[0]>=0 && a[0]<1e12 && a[1]>=0 && a[1]<1e12 && a[2]>=0 && a[2]<1e12 && a[3]==-4);
 int p=open("own-regular",O_CREAT|O_EXCL|O_RDWR,0600);
 K(p>=0);
 char checked[32];int e=ttyname_r(p,checked,sizeof checked);
 errno=0;K(e!=0 && !ttyname(p) && errno==e);
 e=ttyname_r(-1,checked,sizeof checked);
 errno=0;K(e!=0 && !ttyname(-1) && errno==e);
 K(close(p)==0 && unlink("own-regular")==0);
 int master=posix_openpt(O_RDWR|O_NOCTTY|O_CLOEXEC);
 if(master<0){
  K(errno==ENOENT || errno==EACCES || errno==EPERM || errno==ENODEV);
  printf("private PTY unavailable errno=%d (no successful tty mapping)\n",errno);
 }else{
  K(grantpt(master)==0 && unlockpt(master)==0);
  const char *name=ptsname(master);K(name);
  int slave=open(name,O_RDWR|O_NOCTTY|O_CLOEXEC);K(slave>=0);
  K(ttyname_r(slave,checked,sizeof checked)==0 && ttyname(slave)!=0 && !strcmp(checked,ttyname(slave)) && !strcmp(checked,name));
  K(close(slave)==0 && close(master)==0);
  puts("private PTY ttyname and errno route");
 }
 for(int loc=0;loc<2;loc++){
  K(setlocale(LC_ALL,loc?"C.UTF-8":"C")!=0);
  uint64_t h=UINT64_C(0xcbf29ce484222325);
  for(int n=-4;n<=70;n++){
   const unsigned char *s=(const unsigned char *)strsignal(n);K(s);
   do{h=(h^*s)*UINT64_C(0x100000001b3);}while(*s++);
  }
  K(!strcmp(strsignal(INT_MIN),strsignal(0)) && !strcmp(strsignal(INT_MAX),strsignal(0)));
  printf("signal table %016lx\n",(unsigned long)h);
 }
 puts("synthetic LOGNAME and actual getloadavg negative/zero/positive results");
 return 86;
}
