#ifndef VELC_FNMATCH_H
#define VELC_FNMATCH_H
#include <features.h>
#define FNM_PATHNAME 1
#define FNM_FILE_NAME FNM_PATHNAME
#define FNM_NOESCAPE 2
#define FNM_PERIOD 4
#define FNM_LEADING_DIR 8
#define FNM_CASEFOLD 16
#define FNM_NOMATCH 1
#define FNM_NOSYS (-1)
__VELC_BEGIN
int fnmatch(const char *, const char *, int);
__VELC_END
#endif
