// Damage each word of what a loader reads of an object, one at a time, and load
// the file. A loader may accept or refuse it, but the process must live on.
// With "start" the file is a program and is executed: it ends, as the undamaged one
// does with status 42, is refused with 127 or by the kernel, or dies.
#include <dlfcn.h>
#include <elf.h>
#include <fcntl.h>
#include <signal.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/wait.h>
#include <unistd.h>

static unsigned char good[1 << 16], bad[1 << 16];
static size_t length;
static const char *path;
static unsigned loaded, refused, died;
static int start;

static void save(size_t n) {
    int fd = open(path, O_WRONLY | O_CREAT | O_TRUNC, 0700);
    if (fd < 0 || write(fd, bad, n) != (ssize_t)n || close(fd)) _exit(9);
}

// 1 if the object was loaded, 0 if it was refused, -1 if the process died.
static int attempt(size_t n) {
    save(n);
    pid_t p = fork();
    if (p < 0) exit(9);
    if (!p) {
        alarm(10);
        if (start) {
            int null = open("/dev/null", O_WRONLY);
            dup2(null, 2);
            execl(path, path, (char *)0);
            _exit(0);
        }
        void *h = dlopen(path, RTLD_NOW | RTLD_LOCAL);
        if (!h) _exit(dlerror() ? 0 : 3);
        Dl_info info;
        void *a = dlsym(h, "answer");
        dlsym(h, "not_there");
        if (a) dladdr(a, &info);
        dladdr(((void **)h)[0], &info);
        dlclose(h);
        _exit(1);
    }
    int status;
    if (waitpid(p, &status, 0) != p) exit(9);
    if (start && WIFEXITED(status)) {
        int code = WEXITSTATUS(status);
        if (n == length && !memcmp(bad, good, length) && code != 42) return 0;
        status = (code && code != 127) << 8;
    }
    if (!WIFEXITED(status) || WEXITSTATUS(status) > 1) { died++; return -1; }
    if (WEXITSTATUS(status)) { loaded++; return 1; }
    refused++;
    return 0;
}

static void damage(const char *what, size_t at, int verbose) {
    uint32_t old, value;
    memcpy(&old, good + at, 4);
    const uint32_t values[] = {0, ~0u, old + 1, old - 1, old ^ 0x80000000, old + 0x1000, old << 4, 0x7ffffff8};
    for (size_t i = 0; i < sizeof values / sizeof *values; i++) {
        value = values[i];
        if (value == old) continue;
        memcpy(bad, good, length);
        memcpy(bad + at, &value, 4);
        if (attempt(length) < 0 && verbose) printf("%s: word at %zu: %x to %x kills the process\n", what, at, old, value);
    }
}

int main(int argc, char **argv) {
    if (argc != 4 && argc != 5) return 9;
    start = argc == 5;
    int verbose = argv[3][0] == 'v';
    path = argv[2];
    int fd = open(argv[1], O_RDONLY);
    ssize_t n = read(fd, good, sizeof good);
    if (n <= 0 || n == sizeof good) return 9;
    length = n;
    memcpy(bad, good, length);
    if (attempt(length) != 1) { puts("the undamaged object does not load"); return 1; }
    Elf64_Ehdr e;
    memcpy(&e, good, sizeof e);
    for (unsigned i = 0; i < e.e_phnum; i++) {
        Elf64_Phdr p;
        memcpy(&p, good + e.e_phoff + i * sizeof p, sizeof p);
        // The first segment has the headers, hashes, symbols, names and relocations.
        if ((p.p_type == PT_LOAD && !p.p_offset) || p.p_type == PT_DYNAMIC)
            for (size_t at = p.p_offset; at + 4 <= p.p_offset + p.p_filesz; at += 4)
                damage(p.p_type == PT_DYNAMIC ? "dynamic" : "tables", at, verbose);
    }
    for (size_t cut = 0; cut < length; cut += cut < 4096 ? 40 : 512) {
        memcpy(bad, good, length);
        if (attempt(cut) < 0 && verbose) printf("a file of %zu bytes kills the process\n", cut);
    }
    printf("%u loaded, %u refused, %u died\n", loaded, refused, died);
    return died != 0;
}
