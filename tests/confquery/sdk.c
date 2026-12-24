#include <unistd.h>
#ifdef __cplusplus
#define A(expr) static_assert(expr,"conf enum")
#else
#define A(expr) _Static_assert(expr,"conf enum")
#endif
A(_PC_LINK_MAX==0 && _PC_2_SYMLINKS==20 && _PC_FILESIZEBITS==13 && _PC_PATH_MAX==4);
A(_CS_PATH==0 && _CS_POSIX_V7_WIDTH_RESTRICTED_ENVS==5 && _CS_POSIX_V6_ILP32_OFF32_CFLAGS==1116 && _CS_POSIX_V7_THREADS_LDFLAGS==1151);
long (*fd_path)(int,int)=fpathconf;
long (*text_path)(const char *,int)=pathconf;
size_t (*str_query)(int,char *,size_t)=confstr;
int (*page_query)(void)=getpagesize;
int (*table_query)(void)=getdtablesize;
