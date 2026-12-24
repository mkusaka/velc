/* Compiled as both C and C++, with only velc's own public declarations. */
#include <stddef.h>
#include <string.h>

typedef unsigned char byte;
typedef void *(*copy_fn)(void *, const void *, size_t);
typedef void *(*fill_fn)(void *, int, size_t);
typedef int (*compare_fn)(const void *, const void *, size_t);
static copy_fn volatile move_fn = memmove;
static copy_fn volatile copy_fn_ptr = memcpy;
static fill_fn volatile set_fn = memset;
static compare_fn volatile compare = memcmp;
static byte left[32768 + 257];
static byte right[32768 + 257];

static byte pattern(size_t i) {
    return (byte)((i * 223u + 181u) ^ ((i * 131u) >> 11));
}
#if defined(__cplusplus)
extern "C"
#endif
int check(void) {
    if (sizeof(size_t) != 8 || sizeof(ptrdiff_t) != 8 || sizeof(void *) != 8)
        return 1;
    for (size_t i = 0; i != sizeof(left); ++i) right[i] = pattern(i);
    if (copy_fn_ptr(left,right,sizeof(left)) != left) return 2;
    for (size_t i = 0; i != sizeof(left); ++i)
        if (left[i] != pattern(i) || right[i] != pattern(i)) return 3;
    if (compare(left,right,sizeof(left))) return 4;
    for (size_t i = 0; i < 4096; ++i) {
        byte orig = left[i];
        left[i] = (byte)(255u - orig);
        if (compare(left,right,4096) != (int)left[i] - (int)right[i]) return 5;
        left[i] = orig;
    }
    for (size_t d = 1; d <= 257; d += 4) {
        if (move_fn(left+d,left,32768) != left+d) return 6;
        for (size_t j = 0; j < 32768; ++j)
            if (left[d+j] != pattern(j)) return 7;
        if (move_fn(left,left+d,32768) != left) return 8;
        for (size_t j = 0; j < 32768; ++j)
            if (left[j] != pattern(j)) return 9;
    }
    if (set_fn(left,0x1234,sizeof(left)) != left) return 10;
    for (size_t i = 0; i != sizeof(left); ++i) if (left[i] != 0x34) return 11;
    if (set_fn(left,-1,0) != left || *left != 0x34) return 12;
    if (copy_fn_ptr(left,right,0) != left || *left != 0x34) return 13;
    if (move_fn(left,left,0) != left || *left != 0x34) return 14;
    if (compare(left,right,0)) return 15;
    return 0;
}

