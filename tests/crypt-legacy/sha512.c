#include <errno.h>
#include <stddef.h>
#include <stdio.h>
#include <string.h>
extern char *__crypt_sha512(const char *, const char *, char *);
struct record { unsigned char pre, out[128], post; };
int main(void) {
    const char *settings[] = {
        "$6$rounds=1000$", "$6$salt", "$6$rounds=999$salt",
        "$6$rounds=0001000$abcdefghijklmnopQ$", "$6$rounds=+1000$salt",
        "$6$rounds=1000", "$6$rounds=184467440737095516160$salt",
        "$6$rounds=1000$two:bad", "$6$rounds=1000$two\nbad",
        "$6$rounds=1000$abcdefghijklmnop:", "$5$salt", ""
    };
    char key[258];
    for (size_t n = 0; n < 7; ++n) {
        const size_t len = (size_t[]){0,1,3,63,65,256,257}[n];
        for (size_t i = 0; i < len; ++i) key[i] = (char)(1u + (unsigned)(i * 19u % 255u));
        key[len] = 0;
        for (size_t j = 0; j < sizeof(settings)/sizeof(settings[0]); ++j) {
            struct record x;
            memset(&x, 0x50, sizeof(x));
            errno = 73;
            char *result = __crypt_sha512(key, settings[j], (char *)x.out);
            const int err = errno;
            const int same = result == (char *)x.out;
            if (!result || (!same && strcmp(result, "*")) || x.pre != 0x50 || x.post != 0x50) return 10;
            printf("%zu %zu %d %d ", n, j, same, err);
            for (size_t k = 0; k < sizeof(x.out); ++k) printf("%02x", x.out[k]);
            putchar('\n');
        }
    }
    return 0;
}
