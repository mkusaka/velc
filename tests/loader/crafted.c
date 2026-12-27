// What a process sees of the files that crafted.py makes.
#include <dlfcn.h>
#include <signal.h>
#include <stdio.h>
#include <string.h>
#include <sys/wait.h>
#include <unistd.h>

static int fail(const char *what) {
    const char *why = dlerror();
    printf("%s: %s\n", what, why ? why : "no error");
    return 1;
}

int main(int argc, char **argv) {
    if (argc < 3) return 9;
    if (!strcmp(argv[1], "refused")) {
        if (dlopen(argv[2], RTLD_NOW)) return fail("loaded");
        const char *why = dlerror();
        return !why || !strstr(why, argv[3]) ? (puts(why ? why : "no error"), 1) : 0;
    }
    void *p = dlopen(argv[2], RTLD_LAZY);
    if (!p) return fail("not loaded");
    if (!strcmp(argv[1], "early")) return 0;
    void **slot = dlsym(p, "slot");
    if (!slot || *slot) return fail("the slot");
    void *q = dlopen(argv[3], RTLD_NOW | RTLD_GLOBAL);
    if (!q) return fail("no definition");
    if (*slot != dlsym(q, "x")) return fail("not bound");
    pid_t child = fork();
    if (!child) {
        *(void *volatile *)slot = 0;
        _exit(0);
    }
    int status;
    if (child < 0 || waitpid(child, &status, 0) != child) return 9;
    int sealed = WIFSIGNALED(status) && WTERMSIG(status) == SIGSEGV;
    return sealed == !strcmp(argv[4], "sealed") ? 0 : fail("protection");
}
