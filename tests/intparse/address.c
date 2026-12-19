#include <inttypes.h>
#include <stdlib.h>
#include <wchar.h>

extern long __strtol_internal(const char *, char **, int);
extern long long __strtoll_internal(const char *, char **, int);
extern intmax_t __strtoimax_internal(const char *, char **, int);
extern unsigned long __strtoul_internal(const char *, char **, int);
extern unsigned long long __strtoull_internal(const char *, char **, int);
extern uintmax_t __strtoumax_internal(const char *, char **, int);

typedef void (*entry)(void);
#define AT(name) ((entry)(name))
static entry volatile names[] = {
    AT(strtol), AT(strtoll), AT(strtoimax), AT(strtoul), AT(strtoull), AT(strtoumax),
    AT(atoi), AT(atol), AT(atoll),
    AT(wcstol), AT(wcstoll), AT(wcstoimax), AT(wcstoul), AT(wcstoull), AT(wcstoumax)
};
static entry volatile aliases[] = {
    AT(__strtol_internal), AT(__strtoll_internal), AT(__strtoimax_internal),
    AT(__strtoul_internal), AT(__strtoull_internal), AT(__strtoumax_internal)
};

int main(void) {
    for (unsigned i = 0; i < sizeof names / sizeof *names; ++i)
        for (unsigned j = 0; j < i; ++j)
            if (names[i] == names[j]) return 1;
    for (unsigned i = 0; i < sizeof aliases / sizeof *aliases; ++i)
        if (aliases[i] != names[i]) return 2;
    return 0;
}
