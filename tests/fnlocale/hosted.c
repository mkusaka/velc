#define _POSIX_C_SOURCE 200809L
#include <dlfcn.h>
#include <fnmatch.h>
int main(int argc,char **argv) {
    if(argc!=2)return 1;
    void *h=dlopen(argv[1],RTLD_NOW|RTLD_LOCAL);
    if(!h)return 2;
    int (*leaf)(const char*,const char*,int)=(int(*)(const char*,const char*,int))dlsym(h,"fnmatch");
    if(!leaf||leaf("?","a",0)!=0||leaf("?","\xc3\xa9",0)!=FNM_NOMATCH||
       leaf("*.c","example.c",0)!=0) return 3;
    return dlclose(h)!=0;
}
