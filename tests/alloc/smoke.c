#define _GNU_SOURCE
#include <stdlib.h>
#include <malloc.h>
#include <stdint.h>
#include <unistd.h>
#include <errno.h>

#define CHECK(cond, rc) do { if (!(cond)) return (rc); } while (0)
static volatile size_t huge = SIZE_MAX;
static volatile size_t half = SIZE_MAX/2 - 4096;
static volatile size_t zero = 0;
static volatile size_t three = 3;

int main(void) {
    errno = EDOM;
    free(NULL);
    CHECK(errno == EDOM && malloc_usable_size(NULL) == 0, 1);
    unsigned char *p = malloc(33);
    CHECK(p && ((uintptr_t)p % 16 == 0) && malloc_usable_size(p) == 33, 2);
    for (size_t i = 0; i < 33; i++) p[i] = (unsigned char)i;
    errno = EDOM;
    p = realloc(p, 20001);
    CHECK(p && errno == EDOM && malloc_usable_size(p) == 20001, 3);
    for (size_t i = 0; i < 33; i++) CHECK(p[i] == (unsigned char)i, 4);
    errno = EDOM;
    CHECK(reallocarray(p, 3, huge) == NULL && errno == ENOMEM && p[29] == 29, 5);
    CHECK(malloc(half) == NULL && errno == ENOMEM, 6);
    CHECK(realloc(p, half) == NULL && errno == ENOMEM && p[31] == 31, 7);
    CHECK(calloc(2, huge) == NULL && errno == ENOMEM, 8);
    for (size_t i = 0; i < 20001; i++) p[i] = 0xFA;
    errno = EDOM;
    free(p);
    CHECK(errno == EDOM, 9);
    p = calloc(300, 67);
    CHECK(p && malloc_usable_size(p) == 20100, 10);
    for (size_t i = 0; i < 20100; i++) CHECK(p[i] == 0, 11);
    p = realloc(p, zero);
    CHECK(p && malloc_usable_size(p) == 0, 12);
    free(p);
    void *temp = malloc(zero);
    CHECK(temp && malloc_usable_size(temp) == 0, 13);
    free(temp);
    temp = calloc(zero, huge);
    CHECK(temp && malloc_usable_size(temp) == 0, 14);
    free(temp);
    temp = realloc(NULL, 13);
    CHECK(temp && malloc_usable_size(temp) == 13, 15);
    free(temp);
    temp = aligned_alloc(8192, 17);
    CHECK(temp && (uintptr_t)temp % 8192 == 0 && malloc_usable_size(temp) == 17, 16);
    free(temp);
    temp = aligned_alloc(zero, 17);
    CHECK(temp && (uintptr_t)temp % 16 == 0 && malloc_usable_size(temp) == 17, 17);
    free(temp);
    errno = EDOM;
    CHECK(aligned_alloc(three, huge) == NULL && errno == EINVAL, 18);
    CHECK(aligned_alloc(1ULL<<35, 4) == NULL && errno == ENOMEM, 19);
    temp = (void *)(uintptr_t)1;
    errno = EDOM;
    CHECK(posix_memalign(&temp, 4, huge) == EINVAL && (uintptr_t)temp == 1 && errno == EDOM, 20);
    CHECK(posix_memalign(&temp, 24, 62) == EINVAL && (uintptr_t)temp == 1 && errno == EINVAL, 21);
    CHECK(posix_memalign(&temp, 64, huge) == ENOMEM && (uintptr_t)temp == 1 && errno == ENOMEM, 22);
    CHECK(!posix_memalign(&temp, 32, 19) && (uintptr_t)temp % 32 == 0 && malloc_usable_size(temp) == 19, 23);
    free(temp);

    // Every 512-byte class slot plus its fallback, with owners live simultaneously.
    unsigned char *cache[1100];
    for (unsigned i = 0; i < 1100; i++) {
        cache[i] = malloc(512);
        CHECK(cache[i] && (uintptr_t)cache[i] % 16 == 0, 29);
        cache[i][0] = (unsigned char)i;
        cache[i][511] = (unsigned char)(i+17);
    }
    for (unsigned i = 0; i < 1100; i++) {
        CHECK(cache[i][0] == (unsigned char)i && cache[i][511] == (unsigned char)(i+17), 30);
        free(cache[i]);
    }
    for (unsigned i = 0; i < 1100; i++) {
        cache[i] = calloc(512, 1);
        CHECK(cache[i], 31);
        for (unsigned j = 0; j < 512; j++) CHECK(cache[i][j] == 0, 32);
    }
    for (unsigned i = 0; i < 1100; i++) free(cache[i]);

    // Repeat deterministic mixed, live, nonoverlapping runs. Check boundaries and preservation.
    unsigned char *slots[32] = {0};
    size_t lengths[32] = {0};
    unsigned seed = 123456789u;
    for (unsigned step = 0; step < 15000; step++) {
        seed = seed * 1664525u + 1013904223u;
        unsigned i = (seed >> 9) & 31;
        unsigned char tag = (unsigned char)(219 + i);
        if (slots[i]) {
            for (size_t j = 0; j < lengths[i]; j++)
                CHECK(slots[i][j] == tag, 24);
        }
        if (seed % 5 == 0) {
            free(slots[i]);
            slots[i] = NULL;
            lengths[i] = 0;
            continue;
        }
        size_t n = (seed >> 16) % 12345;
        p = reallocarray(slots[i], 1, n);
        CHECK(p && malloc_usable_size(p) == n, 25);
        for (size_t j = 0; j < n && j < lengths[i]; j++)
            CHECK(p[j] == tag, 26);
        for (size_t j = 0; j < n; j++) p[j] = tag;
        slots[i] = p;
        lengths[i] = n;
    }
    for (unsigned i = 0; i < 32; i++) free(slots[i]);
    // Exercise actual kernel allocation failure, not just preflight overflow.
    struct { uint64_t soft, hard; } limit = { 32ULL << 20, 32ULL << 20 };
    register unsigned long arg4 __asm__("r10") = 0;
    long rc = 302; // Linux/x86-64 prlimit64(0, RLIMIT_AS, &limit, NULL)
    __asm__ volatile("syscall" : "+a"(rc) : "D"(0L), "S"(9L), "d"(&limit), "r"(arg4)
                     : "rcx", "r11", "memory");
    CHECK(rc == 0, 33);
    p = malloc(33);
    CHECK(p && malloc_usable_size(p) == 33, 34);
    for (size_t i = 0; i < 33; i++) p[i] = (unsigned char)(0x98+i);
    errno = 0;
    CHECK(realloc(p, (size_t)64 << 20) == NULL && errno == ENOMEM, 35);
    CHECK(malloc_usable_size(p) == 33, 36);
    for (size_t i = 0; i < 33; i++) CHECK(p[i] == (unsigned char)(0x98+i), 37);
    free(p);
    return write(1, "allocator C differential PASS\n", 30) == 30 ? 0 : 27;
}
