#include <errno.h>
#include <stdio.h>
#include <string.h>
FILE *__real_fopen(const char *,const char *);
FILE *__wrap_fopen(const char *p,const char *mode){
 if(!strcmp(p,"/etc/passwd"))return __real_fopen("pw-iter.fixture",mode);
 if(!strcmp(p,"/etc/group"))return __real_fopen("gr-iter.fixture",mode);
 if(!strcmp(p,"pw-iter.fixture") || !strcmp(p,"gr-iter.fixture"))return __real_fopen(p,mode);
 errno=EACCES;return 0;
}
