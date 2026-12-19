#ifndef VELC_MALLOC_H
#define VELC_MALLOC_H
#include <features.h>
#include <stdlib.h>
__VELC_BEGIN
void *valloc(size_t);
void *memalign(size_t, size_t);
size_t malloc_usable_size(void *);
__VELC_END
#endif
