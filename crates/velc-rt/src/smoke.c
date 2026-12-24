#include <sys/auxv.h>
#include <unistd.h>
#include <errno.h>
#include <stdint.h>
#include <fcntl.h>
#include <stdlib.h>

extern char **environ;
static volatile int phase;
static int n_callbacks;
static void extra(void) { ++n_callbacks; }
static void count(void) { if (n_callbacks == 1 && atexit(extra)) _Exit(82); ++n_callbacks; }
static _Thread_local volatile int data = 17;
_Alignas(128) static _Thread_local volatile long aligned_data = 25;
_Alignas(256) static _Thread_local volatile long aligned_bss;

__attribute__((constructor(200)))
static void early(void) {
    if (phase || data != 17 || aligned_data != 25 || aligned_bss != 0 ||
        (uintptr_t)&aligned_data % 128 || (uintptr_t)&aligned_bss % 256)
        _Exit(65);
    aligned_bss = 7;
    data++;
    phase = 1;
}
__attribute__((constructor(300)))
static void later(void) {
    if (phase != 1 || data != 18) _Exit(66);
    phase = 2;
}
__attribute__((destructor(200)))
static void final(void) {
    if (phase != 4 || data != 18 || n_callbacks != 72) _Exit(67);
    if (write(1, "end\n", 4) != 4) _Exit(68);
}
__attribute__((destructor(300)))
static void first_final(void) {
    if (phase != 3) _Exit(69);
    phase = 4;
}
int main(int argc, char **argv, char **envp) {
    if (argc != 3 || !argv[0] || argv[1][0] != 'a' || !argv[2] || argv[3] ||
        envp != environ || !envp[0] || phase != 2 || aligned_bss != 7)
        return 70;
    errno = 200;
    if (getauxval(6) < 4096 || errno != 200) return 71;
    if (getauxval(23) != 0 || errno != 200) return 81;
    if (getauxval(0) != 0 || errno != ENOENT) return 82;
    errno = 200;
    if (getauxval(65535) != 0 || errno != ENOENT) return 72;
    if (read(-1, 0, 0) != -1 || errno != EBADF) return 73;
    if (close(-1) != -1 || errno != EBADF) return 74;
    int fds[2];
    if (pipe(fds) != 0 || errno != EBADF) return 75;
    char byte = 0;
    errno = 150;
    if (getpid() <= 0 || getppid() <= 0 ||
        write(fds[1], "x", 1) != 1 || read(fds[0], &byte, 1) != 1 ||
        byte != 'x' || close(fds[0]) || close(fds[1]) || errno != 150)
        return 76;
    int fd = open("/dev/null", O_RDONLY | O_CLOEXEC);
    if (fd < 0 || close(fd)) return 78;
    fd = openat(AT_FDCWD, argv[2], O_CREAT | O_EXCL | O_RDWR, 0600);
    if (fd < 0 || pwrite(fd, "z", 1, 2) != 1 || lseek(fd, 0, SEEK_END) != 3 ||
        pread(fd, &byte, 1, 2) != 1 || byte != 'z' || fsync(fd) || close(fd) ||
        unlink(argv[2])) return 79;
    for (int i = 0; i < 71; ++i) if (atexit(count)) return 81;
    if (write(1, "main\n", 5) != 5) return 77;
    phase = 3;
    return 23;
}
