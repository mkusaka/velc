// A program that ends as soon as the linker has done its work.
#include <errno.h>
#include <stdlib.h>
#include <unistd.h>

extern char **environ;
int counter = 41;
int *pointer = &counter;
static int ready;
__attribute__((constructor)) static void prepare(void) { ready = 1; }

int main(void) {
    if (!environ || errno) return 1;
    _exit(*pointer + ready);
}
