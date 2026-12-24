#define _GNU_SOURCE
#include <dlfcn.h>
#include <stdio.h>
#include <sys/stat.h>
extern int native_relay(void);
static int owns(const char *name,const char *file){
 void *p=dlsym(RTLD_DEFAULT,name); Dl_info v; struct stat a,b;
 return p && dladdr(p,&v) && !stat(v.dli_fname,&a) && !stat(file,&b) && a.st_dev==b.st_dev && a.st_ino==b.st_ino;
}
int main(int argc,char **av){
 if(argc!=3 || !owns("native_relay",av[1]) || !owns("compress2",av[2]) || !owns("uncompress",av[2])) return 3;
 if(native_relay())return 4;
 puts("native indirect zlib: 49152 byte round trip");return 0;
}
