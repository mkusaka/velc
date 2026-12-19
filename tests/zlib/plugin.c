#define _GNU_SOURCE
#include <dlfcn.h>
#include <stdio.h>
#include <string.h>
#include <sys/stat.h>
#include <stdint.h>
typedef int (*Z)(unsigned char*,unsigned long*,const unsigned char*,unsigned long,int);
typedef int (*U)(unsigned char*,unsigned long*,const unsigned char*,unsigned long);
int main(int n,char **v){if(n!=2)return 1;void*h=dlopen(v[1],RTLD_NOW|RTLD_LOCAL);if(!h){const char *e=dlerror();if(e)fprintf(stderr,"%s\n",e);return 2;}
 Z z=(Z)dlsym(h,"compress2");U u=(U)dlsym(h,"uncompress");if(!z||!u)return 3;
 Dl_info di;struct stat a,b;if(!dladdr((void*)z,&di)||!di.dli_fname||stat(di.dli_fname,&a)||stat(v[1],&b)||a.st_dev!=b.st_dev||a.st_ino!=b.st_ino)return 4;
 unsigned char buf[8192],c[8640],out[8192];for(unsigned i=0;i<sizeof buf;i++)buf[i]=(unsigned char)((i*19)^i);
 for(int level=0;level<10;level++){unsigned long cn=sizeof c,nn=sizeof out;if(z(c,&cn,buf,sizeof buf,level)||u(out,&nn,c,cn)||nn!=sizeof buf||memcmp(out,buf,sizeof buf))return 5;printf("%d %lu %lu\n",level,cn,nn);}
 return !!dlclose(h);}
