#define _GNU_SOURCE
#include <time.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>
#include <errno.h>
#include <sys/mman.h>
static unsigned char logbuf[32768];
static size_t used;
static void drain(void){size_t i=0;while(i<used){ssize_t n=write(1,logbuf+i,used-i);if(n<=0)_Exit(70);i+=n;}used=0;}
static void emit(unsigned char b){if(used==sizeof logbuf)drain();logbuf[used++]=b;}
static const char *fmt[]={"%a %A %b %B %h", "%c|%x|%X|%D|%F|%r|%R|%T", "%C %Y %y %G %g %U %W %V %u %w",
 "%d/%e/%I/%H/%j/%m/%M/%p/%S", "%s/%z/%Z", "%n%t%%", "%Od/%Ec/%Om", "%-d/%_m/%0e", "", "%", "%Q", "literal%Q", "%+9Y|%08Y|%6C|%+11F|%08G|%+Y|%5d", "%999999999999999999999999Y" };
static void one(const struct tm *t,unsigned format,size_t cap){
 unsigned char b[128];memset(b,0x9b,sizeof b);errno=EBUSY;
 size_t n=strftime((char*)b,cap,fmt[format],t);
 emit(n);emit(errno);
 for(size_t i=0;i<sizeof b;i++)emit(b[i]);
}
int main(void){
 const char *zones[]={"UTC0","JST-9","EST5EDT,M3.2.0/2,M11.1.0/2","NST3:30","<+0545>-5:45"};
 const size_t caps[]={0,1,2,3,7,15,31,63,127};
 for(unsigned z=0;z<sizeof zones/sizeof zones[0];z++){
  if(setenv("TZ",zones[z],1)) return 71;
  for(time_t s=-2208988800LL;s<4102444800LL;s+=1701263){
   struct tm t;
   if(!localtime_r(&s,&t))return 72;
   for(unsigned f=0;f<sizeof fmt/sizeof fmt[0];f++)
    for(unsigned c=0;c<sizeof caps/sizeof caps[0];c++)one(&t,f,caps[c]);
  }
 }
 time_t zero=0;struct tm t;if(!gmtime_r(&zero,&t))return 73;
 char *m=mmap(NULL,8192,PROT_READ|PROT_WRITE,MAP_PRIVATE|MAP_ANONYMOUS,-1,0);
 if(m==MAP_FAILED||mprotect(m+4096,4096,PROT_NONE))return 74;
 if(strftime(m+4096-11,11,"%F",&t)!=10||strcmp(m+4096-11,"1970-01-01"))return 75;
 if(strftime(m+4096-10,10,"%F",&t)!=0||m[4095])return 76;
 if(munmap(m,8192))return 77;
 drain();return 40;
}
