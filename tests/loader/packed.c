#include <dlfcn.h>
#include <stdio.h>

int main(int argc, char **argv) {
    void *h = argc == 2 ? dlopen(argv[1], RTLD_NOW) : 0;
    int (*sum)(void) = h ? (int (*)(void))dlsym(h, "sum") : 0;
    if (!sum) { puts(dlerror()); return 1; }
    printf("%d\n", sum());
    return 0;
}
