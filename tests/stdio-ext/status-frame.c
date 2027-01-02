#define _GNU_SOURCE
#include <errno.h>
#include <pthread.h>
#include <stdio.h>
#include <stdio_ext.h>
#include <unistd.h>

extern int _IO_feof_unlocked(FILE *);
extern int _IO_ferror_unlocked(FILE *);

static void *idle(void *p) { return p; }

static int status(FILE *f, int eof, int error)
{
    errno = EINTR;
    return feof(f) == eof && feof_unlocked(f) == eof && _IO_feof_unlocked(f) == eof &&
        ferror(f) == error && ferror_unlocked(f) == error && _IO_ferror_unlocked(f) == error &&
        errno == EINTR;
}

int main(void)
{
    alarm(30);
    pthread_t thread;
    if (pthread_create(&thread, NULL, idle, NULL) || pthread_join(thread, NULL)) return 1;
    char bytes[] = "abc";
    FILE *f = fmemopen(bytes, 3, "r");
    if (!f) return 2;
    flockfile(f);
    if (!status(f, 0, 0) || fputc('x', f) != EOF || !status(f, 0, 1) || fgetc(f) != 'a') return 3;
    size_t n = 0, m = 0;
    const char *p = __freadptr(f, &n);
    if (!p || n != 2 || p[0] != 'b' || p[1] != 'c') return 4;
    errno = EBUSY;
    clearerr_unlocked(f);
    if (errno != EBUSY || __freadptr(f, &m) != p || m != n ||
        p[0] != 'b' || p[1] != 'c' || !status(f, 0, 0)) return 4;
    if (fgetc(f) != 'b' || fgetc(f) != 'c' || fgetc(f) != EOF || !status(f, 1, 0)) return 5;
    errno = EBUSY;
    clearerr(f);
    if (errno != EBUSY || !status(f, 0, 0)) return 6;
    errno = EBUSY;
    if (fileno(f) != -1 || errno != EBADF) return 7;
    errno = EBUSY;
    if (fileno_unlocked(f) != -1 || errno != EBADF) return 8;
    funlockfile(f);
    if (fclose(f)) return 9;

    f = tmpfile();
    if (!f) return 10;
    errno = EBUSY;
    int fd = fileno(f);
    if (fd < 0 || errno != EBUSY || fileno_unlocked(f) != fd || errno != EBUSY) return 11;
    if (fclose(f)) return 12;
    alarm(0);
    puts("PASS FILE status, recursive aliases, cursor frame and descriptor errno");
    return 0;
}
