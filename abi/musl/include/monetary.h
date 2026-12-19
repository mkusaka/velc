#ifndef VELC_MONETARY_H
#define VELC_MONETARY_H
#include <features.h>
#include <stddef.h>
#include <sys/types.h>
#include <locale.h>
#ifndef VELC_LOCALE_T
#define VELC_LOCALE_T
typedef struct __locale_struct *locale_t;
#endif
__VELC_BEGIN
ssize_t strfmon(char *__restrict,size_t,const char *__restrict,...);
ssize_t strfmon_l(char *__restrict,size_t,locale_t,const char *__restrict,...);
__VELC_END
#endif
