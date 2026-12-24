#define _GNU_SOURCE
#include <errno.h>
#include <fcntl.h>
#include <limits.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <sys/auxv.h>
#include <sys/resource.h>
#include <sys/wait.h>
#include <unistd.h>
#define K(x) do{if(!(x)){fprintf(stderr,"line %d errno %d\n",__LINE__,errno);return 1;}}while(0)
static uint64_t h=UINT64_C(0xcbf29ce484222325);
static void mix(uint64_t x){h=(h^x)*UINT64_C(0x100000001b3);}
static int all(void){
 static const long pv[]={8,255,255,255,4096,4096,1,1,0,1,-1,-1,-1,64,4096,4096,4096,4096,4096,-1,1};
 int fd=open("owned",O_CREAT|O_EXCL|O_RDWR,0600);
 K(fd>=0);
 for(int k=-64;k<128;k++){
  long expected=(k>=0 && k<21)?pv[k]:-1;
  int e=(k>=0 && k<21)?ERANGE:EINVAL;
  errno=ERANGE;K(pathconf("path-absent",k)==expected && errno==e);
  errno=ERANGE;K(pathconf("owned",k)==expected && errno==e);
  errno=ERANGE;K(fpathconf(fd,k)==expected && errno==e);
  errno=ERANGE;K(fpathconf(-1,k)==expected && errno==e);
  mix((uint64_t)expected);mix((unsigned)e);
 }
 K(close(fd)==0 && unlink("owned")==0);
 for(int k=-100;k<1210;k++){
  const char *want=k==0?"/bin:/usr/bin":(k==1||k==5||(k>=1116&&k<=1151)?"":0);
  size_t z=want?strlen(want)+1:0;
  for(size_t n=0;n<=32;n++){
   size_t copied=want && n?(z-1<n-1?z-1:n-1):0;
   char buf[35];memset(buf,0x33,sizeof buf);
   errno=EBADF;size_t r=confstr(k,n?buf+1:0,n);
   K(r==z && errno==(want?EBADF:EINVAL) && buf[0]==0x33);
   if(want && n){K(memcmp(buf+1,want,copied)==0 && buf[copied+1]==0);}
   for(size_t i=(want && n)?copied+2:1;i<sizeof buf;i++)K(buf[i]==0x33);
   mix(r);mix((unsigned char)buf[1]);
  }
 }
 errno=ERANGE;K(getpagesize()==(int)getauxval(AT_PAGESZ) && errno==ERANGE);
 K(getpagesize()==sysconf(_SC_PAGESIZE));
 struct rlimit old;K(getrlimit(RLIMIT_NOFILE,&old)==0);
 K(getdtablesize()==(old.rlim_cur>(rlim_t)INT_MAX?INT_MAX:(int)old.rlim_cur));
 pid_t child=fork();K(child>=0);
 if(child==0){
  if(old.rlim_cur<8)_exit(91);
  old.rlim_cur=old.rlim_cur<32?8:32;
  if(setrlimit(RLIMIT_NOFILE,&old)!=0 || getdtablesize()!=(int)old.rlim_cur)_exit(92);
  _exit(0);
 }
 int st;K(waitpid(child,&st,0)==child && st==0);
 struct rlimit remains;K(getrlimit(RLIMIT_NOFILE,&remains)==0 && remains.rlim_cur==old.rlim_cur && remains.rlim_max==old.rlim_max);
 printf("native confstr/pathconf buffer/errno and child fd limit %016lx\n",(unsigned long)h);
 return 75;
}
int main(void){return all();}
