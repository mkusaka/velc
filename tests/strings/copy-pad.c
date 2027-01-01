#define _POSIX_C_SOURCE 200809L
#include <stdio.h>
#include <string.h>

int main(void)
{
    char src[80], bytes[96];
    unsigned count = 0;
    for (size_t len = 0; len < 65; len++) {
        for (size_t i = 0; i < len; i++) src[i] = (char)('a' + i % 26);
        src[len] = 0;
        for (size_t n = 0; n < 65; n++) {
            for (size_t offset = 1; offset <= 16; offset += 5) {
                char *dst = bytes + offset;
                size_t stop = len < n ? len : n;
                for (int end_pointer = 0; end_pointer < 2; end_pointer++) {
                    memset(bytes, '@', sizeof bytes);
                    char *r = end_pointer ? stpncpy(dst, src, n) : strncpy(dst, src, n);
                    if (r != dst + (end_pointer ? stop : 0)) return 1;
                    for (size_t j = 0; j < sizeof bytes; j++) {
                        char expected = '@';
                        if (j >= offset && j < offset + n)
                            expected = j - offset < stop ? src[j - offset] : 0;
                        if (bytes[j] != expected) return 2;
                    }
                    count++;
                }
            }
        }
    }
    printf("strncpy and stpncpy: %u exact padded frames and return pointers\n", count);
    return 0;
}
