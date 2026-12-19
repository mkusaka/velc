#define _GNU_SOURCE
#include <unistd.h>
#include <errno.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
#include <dlfcn.h>
extern int startup_value(void);
static int before;
__attribute__((constructor)) static void add(void){before=startup_value();write(1,"a",1);}
__attribute__((destructor)) static void finish(void){write(1,"A",1);}
int main(int argc,char**argv){
 if(argc!=2||before!=12||startup_value()!=12||errno!=123)return 3;
 Dl_info info;struct stat a,b;void *p=(void*)startup_value;
 if(!dladdr(p,&info)||!info.dli_fname||stat(info.dli_fname,&a)||stat(argv[1],&b)||a.st_dev!=b.st_dev||a.st_ino!=b.st_ino)return 4;
 void *v=dlsym(RTLD_DEFAULT,"startup_value");if(v!=p)return 5;
 unsigned char *q=malloc(20);if(!q)return 6;memset(q,7,20);if(q[3]!=7)return 7;free(q);
 write(1,"m",1);return 0;}
