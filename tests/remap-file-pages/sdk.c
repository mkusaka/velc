#include <sys/mman.h>
#if defined(_GNU_SOURCE)
int (*const declaration)(void *, size_t, int, size_t, int) = remap_file_pages;
#else
int remap_file_pages; /* Conflicting declaration if the header exposes it. */
#endif
