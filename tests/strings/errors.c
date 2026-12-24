#define _GNU_SOURCE
#include <dlfcn.h>
#include <errno.h>
#include <limits.h>
#include <locale.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <sys/stat.h>
#include <unistd.h>

/* Resolve each implementation from its exact DSO rather than accidentally
 * inheriting a reference function through the loader's global scope. */
static void *symbol(void *handle, const char *key, const char *path) {
    void *address = dlsym(handle, key);
    Dl_info info; struct stat want, got;
    if (!address || dladdr(address,&info) == 0 ||
        stat(info.dli_fname,&got) || stat(path,&want) ||
        want.st_ino != got.st_ino || want.st_dev != got.st_dev) {
        fprintf(stderr,"wrong owner for %s\n",key); exit(31);
    }
    return address;
}
struct api {
    char *(*message)(int);
    char *(*localized)(int,locale_t);
    int (*reentrant)(int,char*,size_t);
};
static struct api bind(const char *path) {
    void *handle=dlopen(path,RTLD_LOCAL|RTLD_NOW);
    if(!handle) exit(32);
    struct api a={symbol(handle,"strerror",path),symbol(handle,"strerror_l",path),
                  symbol(handle,"strerror_r",path)};
    if (a.localized!=symbol(handle,"__strerror_l",path)
        || a.reentrant!=symbol(handle,"__xpg_strerror_r",path)) exit(33);
    return a;
}
static char *guard(size_t n) {
    char *p=mmap(0,3*n,PROT_NONE,MAP_PRIVATE|MAP_ANONYMOUS,-1,0);
    if (p==MAP_FAILED || mprotect(p+n,n,PROT_READ|PROT_WRITE)) exit(34);
    return p+n;
}
int main(int argc,char **argv) {
    if(argc!=3) return 35;
    size_t page=sysconf(_SC_PAGESIZE), checked=0;
    struct api candidate=bind(argv[1]), reference=bind(argv[2]);
    locale_t loc=newlocale(LC_ALL_MASK,"C",(locale_t)0);
    if(!loc) return 36;
    char *left=guard(page), *right=guard(page);
    for(int i=-257;i<=4097;i++){
        const int code=i==-257?INT_MIN:i==4097?INT_MAX:i;
        errno=777;
        const char *text=reference.message(code);
        if (strcmp(candidate.message(code),text) ||
            strcmp(candidate.localized(code,loc),reference.localized(code,loc)) ||
            errno!=777) return 37;
        size_t len=strlen(text);
        for(size_t n=0;n<=len+3;n++) {
            for(size_t edge=0;edge<2;edge++){
                size_t off=edge?page-n:0;
                memset(left,0xbd,page); memset(right,0xbd,page);
                errno=778;
                int a=candidate.reentrant(code,left+off,n);
                if(errno!=778)return 38;
                int b=reference.reentrant(code,right+off,n);
                if(a!=b || a!=(n>len?0:ERANGE) || memcmp(left,right,page)) return 39;
                ++checked;
            }
        }
    }
    freelocale(loc);
    printf("PASS error strings: %zu guarded C-locale capacities and exact status\n",checked);
    return 0;
}
