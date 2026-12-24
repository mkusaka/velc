#define main fixture_null_queries
#include "query.c"
#undef main
#include <dlfcn.h>
#include <sys/stat.h>
#include <string.h>

int main(int argc, char **argv)
{
    Dl_info owner;
    struct stat library, actual;
    if (argc != 2 || !dladdr((void *)adjtime, &owner) || !owner.dli_fname ||
        stat(argv[1], &library) || stat(owner.dli_fname, &actual) ||
        library.st_dev != actual.st_dev || library.st_ino != actual.st_ino)
        return 95;
    return fixture_null_queries();
}
