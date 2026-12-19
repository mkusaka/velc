#ifndef VELC_GLOB_H
#define VELC_GLOB_H
#include <features.h>
#include <stddef.h>
typedef struct {size_t gl_pathc; char **gl_pathv; size_t gl_offs; int __dummy1; void *__dummy2[5];} glob_t;
#define GLOB_ERR 1
#define GLOB_MARK 2
#define GLOB_NOSORT 4
#define GLOB_DOOFFS 8
#define GLOB_NOCHECK 16
#define GLOB_APPEND 32
#define GLOB_NOESCAPE 64
#define GLOB_PERIOD 128
#define GLOB_TILDE 4096
#define GLOB_TILDE_CHECK 16384
#define GLOB_NOSPACE 1
#define GLOB_ABORTED 2
#define GLOB_NOMATCH 3
#define GLOB_NOSYS 4
#ifdef _LARGEFILE64_SOURCE
#define glob64 glob
#define globfree64 globfree
#define glob64_t glob_t
#endif
__VELC_BEGIN
int glob(const char *, int, int (*)(const char *, int), glob_t *);
void globfree(glob_t *);
__VELC_END
#endif
