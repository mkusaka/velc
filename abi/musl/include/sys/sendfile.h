#ifndef VELC_SYS_SENDFILE_H
#define VELC_SYS_SENDFILE_H
#include <unistd.h>
__VELC_BEGIN
ssize_t sendfile(int, int, off_t *, size_t);
__VELC_END
#ifdef _LARGEFILE64_SOURCE
#define sendfile64 sendfile
#define off64_t off_t
#endif
#endif
