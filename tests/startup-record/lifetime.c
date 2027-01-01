#define _GNU_SOURCE
#include <assert.h>
#include <errno.h>
#include <pthread.h>
#include <sched.h>
#include <stdint.h>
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

static void *observe_exit(void *argument)
{
    const char *mode = argument;
    if (!strcmp(mode, "join")) {
        void *result = NULL;
        assert(!pthread_join(first, &result) && result == &answer);
    } else {
        while (syscall(SYS_tgkill, getpid(), tid, 0) == 0) sched_yield();
        assert(errno == ESRCH);
        if (!strcmp(mode, "detach-after")) assert(!pthread_detach(first));
    }
    check_record();
    return NULL;
}

static void exercise(const char *mode)
{
    pthread_t observer;
    if (!strcmp(mode, "detach-before")) assert(!pthread_detach(first));
    assert(!pthread_create(&observer, NULL, observe_exit, (void *)mode));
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
    assert(!atexit(check_record));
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
