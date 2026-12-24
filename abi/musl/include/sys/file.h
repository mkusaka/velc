#ifndef VELC_SYS_FILE_H
#define VELC_SYS_FILE_H
#include <features.h>
#include <fcntl.h>
#define LOCK_SH 1
#define LOCK_EX 2
#define LOCK_NB 4
#define LOCK_UN 8
__VELC_BEGIN
int flock(int, int);
__VELC_END
#endif
