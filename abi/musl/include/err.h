#ifndef VELC_ERR_H
#define VELC_ERR_H
#include <features.h>
#include <stdarg.h>
__VELC_BEGIN
void warn(const char *, ...);
void warnx(const char *, ...);
void vwarn(const char *, va_list);
void vwarnx(const char *, va_list);
__VELC_NORETURN void err(int, const char *, ...);
__VELC_NORETURN void errx(int, const char *, ...);
__VELC_NORETURN void verr(int, const char *, va_list);
__VELC_NORETURN void verrx(int, const char *, va_list);
__VELC_END
#endif
