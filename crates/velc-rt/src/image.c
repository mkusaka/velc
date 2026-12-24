#define _GNU_SOURCE
#include <dlfcn.h>
#include <errno.h>
#include <link.h>
#include <stddef.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>
#include <sys/auxv.h>
#include <unistd.h>

_Static_assert(sizeof(struct dl_phdr_info)==64 &&
               offsetof(struct dl_phdr_info,dlpi_adds)==32 &&
               offsetof(struct dl_phdr_info,dlpi_tls_data)==56,"native phdr callback layout");
#if WITH_TLS
static _Thread_local int tls __attribute__((aligned(64)))=137;
#endif
static unsigned seen;
static int inspect(struct dl_phdr_info *i,size_t n,void *user) {
    if(n!=sizeof(*i)||user!=&seen||seen++!=0)return 10;
    if(i->dlpi_addr || strcmp(i->dlpi_name,"/proc/self/exe") ||
       i->dlpi_adds||i->dlpi_subs)return 11;
    if(i->dlpi_phnum!=getauxval(AT_PHNUM) ||
       (uintptr_t)i->dlpi_phdr!=getauxval(AT_PHDR))return 12;
    unsigned loads=0,thread=0;
    for(size_t k=0;k<i->dlpi_phnum;k++) {
        if(i->dlpi_phdr[k].p_type==PT_LOAD)loads++;
        if(i->dlpi_phdr[k].p_type==PT_TLS)thread++;
    }
    if(!loads||thread!=WITH_TLS||i->dlpi_tls_modid!=WITH_TLS)return 13;
#if WITH_TLS
    if(!i->dlpi_tls_data||i->dlpi_tls_data!=(void*)&tls||tls!=137)return 14;
    *(int*)i->dlpi_tls_data=139;
#else
    if(i->dlpi_tls_data)return 15;
#endif
    return 71;
}
int main(void) {
    char *saved[]={"TAG=value","T=second","TAG=third","EMPTY=","ONLY","=bad","X==ok",NULL};
    char **original=environ;
    environ=saved;
    errno=185;
    if(getenv("TAG")!=saved[0]+4||secure_getenv("TAG")!=saved[0]+4||
       getenv("T")!=saved[1]+2||getenv("EMPTY")!=saved[3]+6||
       !getenv("X")||strcmp(getenv("X"),"=ok"))return 1;
    const char *names[]={"TAG=","","=","TA","TAG2","missing","ONLY","TAG=wrong"};
    for(size_t k=0;k<sizeof(names)/sizeof(*names);k++)
        if(getenv(names[k])||secure_getenv(names[k]))return 2;
    environ=NULL;
    if(getenv("TAG")||errno!=185)return 3;
    environ=original;
    Dl_info marker={(void*)1,(void*)2,(void*)3,(void*)4};
    if(dladdr((void*)&inspect,&marker)!=0||(uintptr_t)marker.dli_fname!=1||
       (uintptr_t)marker.dli_saddr!=4)return 4;
    int result=dl_iterate_phdr(inspect,&seen);
    if(result!=71 || seen!=1)return result?result:5;
#if WITH_TLS
    if(tls!=139)return 17;
#endif
    return 32;
}
