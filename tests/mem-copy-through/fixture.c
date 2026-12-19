// Every libc call receives valid, disjoint source and destination arrays for n bytes.
#define _GNU_SOURCE 1
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <unistd.h>

static void *(*volatile run)(void *, const void *, int, size_t) = memccpy;
static uint64_t digest = UINT64_C(1469598103934665603);
static unsigned long trials;
static void fail(const char *what, size_t n, size_t i) {
    fprintf(stderr, "memccpy %s: n=%zu i=%zu trial=%lu\n", what, n, i, trials);
    exit(1);
}
static void record(unsigned x) {
    digest = (digest ^ x) * UINT64_C(1099511628211);
}
static void test(unsigned char *sb, unsigned char *db, size_t p, size_t n,
                 size_t so, size_t d, int key, size_t first, size_t second) {
    const unsigned char k = (unsigned char)key;
    unsigned char *s = sb + so, *dst = db + d;
    const size_t count = first < n ? first + 1 : n;
    ++trials;
    for (size_t i = 0; i < p; ++i) sb[i] = (unsigned char)(k + 1u + i % 255);
    for (size_t i = 0; i < p; ++i) db[i] = (unsigned char)(0xdb ^ (i & 255));
    if (first < n) s[first] = k;
    if (second < n) s[second] = k;
    void *wanted = first < n ? dst + count : NULL;
    if (run(dst, s, key, n) != wanted) fail("return/address", n, first);
    record(wanted != NULL); record((unsigned)count);
    for (size_t i = 0; i < p; ++i) {
        unsigned char original = (unsigned char)(k + 1u + i % 255);
        if ((first < n && i == so + first) || (second < n && i == so + second)) original = k;
        if (sb[i] != original) fail("source changed", n, i);
        unsigned char expect = (unsigned char)(0xdb ^ (i & 255));
        if (i >= d && i - d < count) expect = s[i-d];
        if (db[i] != expect) fail("copied bytes or frame", n, i);
        record(db[i]);
    }
}

int main(void) {
    const long pagesize = sysconf(_SC_PAGESIZE);
    if (pagesize != 4096) return 90;
    const size_t p = (size_t)pagesize;
    unsigned char *s0 = mmap(NULL, 3*p, PROT_NONE, MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
    unsigned char *d0 = mmap(NULL, 3*p, PROT_NONE, MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
    if (s0 == MAP_FAILED || d0 == MAP_FAILED) return 91;
    if (mprotect(s0+p,p,PROT_READ|PROT_WRITE) || mprotect(d0+p,p,PROT_READ|PROT_WRITE)) return 92;
    const size_t sizes[] = {0,1,2,7,8,15,16,17,31,32,33,63,64,65,127,128,129,
                             255,256,257,511,512,513,1023,1024,1025,2047,2048,
                             2049,4031,4095,4096};
    const int keys[] = {0, 1, 127, 128, 255, -1, -128, -256, 0x17f, 0x2ff};
    for (size_t z = 0; z < sizeof sizes / sizeof sizes[0]; ++z) {
        size_t n = sizes[z], avail = p-n;
        const size_t offsets[] = {0, avail/3, avail};
        for (unsigned m = 0; m < 3; ++m)
            for (unsigned j = 0; j < 3; ++j)
                for (size_t k = 0; k < sizeof keys/sizeof keys[0]; ++k) {
                    size_t so = offsets[m], d = offsets[j];
                    test(s0+p,d0+p,p,n,so,d,keys[k],n,n);
                    if (n) {
                        test(s0+p,d0+p,p,n,so,d,keys[k],0,n-1);
                        test(s0+p,d0+p,p,n,so,d,keys[k],n/2,n-1);
                        test(s0+p,d0+p,p,n,so,d,keys[k],n-1,n);
                    }
                }
    }
    if (munmap(s0,3*p) || munmap(d0,3*p)) return 93;
    if (trials!=11250) return 94;
    printf("PASS memccpy: %lu guarded calls, source/frame/return oracle and digest %016llx\n", trials, (unsigned long long)digest);
    return 0;
}
