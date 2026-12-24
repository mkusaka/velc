#ifndef VELC_ULIMIT_H
#define VELC_ULIMIT_H
#include <features.h>
#define UL_GETFSIZE 1
#define UL_SETFSIZE 2
__VELC_BEGIN
long ulimit(int, ...);
__VELC_END
#endif
