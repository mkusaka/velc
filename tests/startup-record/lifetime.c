#define _GNU_SOURCE
#include <assert.h>
#include <errno.h>
#include <pthread.h>
#include <sched.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <sys/syscall.h>
#include <sys/wait.h>
#include <unistd.h>

extern char __bss_start[], _end[];

static pthread_t first;
static uintptr_t first_page;
static long page, tid;
static char answer;
#ifdef TLS_BYTES
static _Thread_local volatile int initialized = 23;
static _Thread_local volatile unsigned char blank[TLS_BYTES];
#endif

static void check_record(void)
{
    unsigned char resident;
    assert(mincore((void *)first_page, (size_t)page, &resident) == 0);
}

static void say(const char *line)
{
    assert(write(1, line, strlen(line)) == (ssize_t)strlen(line));
}

static void at_exit(void)
{
    check_record();
    say("exit checked\n");
}

static int first_exited(void)
{
    char path[64], line[256];
    snprintf(path, sizeof path, "/proc/self/task/%ld/stat", tid);
    FILE *file = fopen(path, "r");
    if (!file) {
        assert(errno == ENOENT || errno == ESRCH);
        return 1;
    }
    char *fields = fgets(line, sizeof line, file) ? strrchr(line, ')') : NULL;
    assert(!fclose(file));
    // A Linux thread-group leader can remain visible as a zombie.
    return fields && fields[1] == ' ' && (fields[2] == 'Z' || fields[2] == 'X');
}

static void *observe_exit(void *argument)
{
    const char *mode = argument;
    if (!strcmp(mode, "join")) {
        void *result = NULL;
        assert(!pthread_join(first, &result) && result == &answer);
    } else {
        while (!first_exited()) sched_yield();
        if (!strcmp(mode, "detach-after")) assert(!pthread_detach(first));
    }
    check_record();
    say("observer checked\n");
    return NULL;
}

static void exercise(const char *mode)
{
    pthread_t observer;
    // The control: the process ends instead of its first thread.
    int premature = !strcmp(mode, "premature");
    if (premature) mode = "join";
    if (!strcmp(mode, "detach-before")) assert(!pthread_detach(first));
    assert(!pthread_create(&observer, NULL, observe_exit, (void *)mode));
    if (premature) exit(0);
    pthread_exit(&answer);
}

int main(int argc, char **argv)
{
    assert(argc == 2);
    alarm(10);
    first = pthread_self();
    page = sysconf(_SC_PAGESIZE);
    assert(page > 0);
    first_page = (uintptr_t)first & ~((uintptr_t)page - 1);
    int builtin = (uintptr_t)__bss_start <= (uintptr_t)first && (uintptr_t)first < (uintptr_t)_end;
#if defined(TLS_BYTES) && TLS_BYTES > 32
    assert(!builtin);
#else
    assert(builtin);
#endif
    tid = syscall(SYS_gettid);
#ifdef TLS_BYTES
    assert(initialized == 23 && blank[TLS_BYTES-1] == 0);
    blank[TLS_BYTES-1] = 17;
#endif
    assert(!atexit(at_exit));
    if (!strcmp(argv[1], "fork")) {
        int status;
        pid_t pid = fork();
        assert(pid >= 0);
        if (!pid) {
#ifdef TLS_BYTES
            assert(blank[TLS_BYTES-1] == 17 && initialized == 23);
#endif
            exercise("join");
        }
        assert(waitpid(pid, &status, 0) == pid && status == 0);
    } else if (strcmp(argv[1], "exit")) {
        exercise(argv[1]);
    }
    return 0;
}
