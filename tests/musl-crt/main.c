#define _GNU_SOURCE 1
#include <errno.h>
#include <pthread.h>
#include <stdlib.h>
#include <string.h>
#include <sys/auxv.h>
#include <unistd.h>

static _Thread_local volatile unsigned tls_init = 41;
static _Thread_local volatile unsigned tls_zero;
static unsigned stage;
extern char **environ;
#define C(x) do { if (!(x)) _Exit(__LINE__); } while (0)
#define SAY(x) do { C(write(1, x "\n", sizeof(x)) == sizeof(x)); } while (0)
void _init(void) { C(stage == 0 && tls_init == 41 && tls_zero == 0); stage = 1; SAY("init"); }
void _fini(void) { C(stage == 6 && tls_init == 43 && tls_zero == 7); SAY("fini"); }
static void __attribute__((constructor)) ctor(void)
{
    C(stage == 1 && tls_init == 41 && tls_zero == 0);
    C(environ && strcmp(getenv("VELC_STARTUP_TEST"),"owned") == 0 && getauxval(AT_PAGESZ) == 4096);
    stage = 2; ++tls_init; tls_zero = 7; SAY("ctor");
}
static void __attribute__((destructor)) dtor(void)
{
    C(stage == 5 && tls_init == 43 && tls_zero == 7); stage = 6; SAY("dtor");
}
static void clean(void) { C(stage == 4 && tls_init == 43 && tls_zero == 7); stage = 5; SAY("atexit"); }
static void *worker(void *p)
{
    C(tls_init == 41 && tls_zero == 0 && errno == 0);
    ++tls_init; tls_zero = 9; errno = 19;
    return p;
}
int main(int argc, char **argv, char **envp)
{
    C(argc == 3 && argv[argc] == NULL && strcmp(argv[1],"one") == 0 && strcmp(argv[2],"two") == 0);
    C(stage == 2 && tls_init == 42 && tls_zero == 7);
    C(envp == environ && strcmp(envp[1],"VELC_STARTUP_TEST=owned") == 0);
    pthread_t th;
    void *out = NULL;
    C(pthread_create(&th, NULL,worker,&stage) == 0);
    C(pthread_join(th,&out) == 0 && out == &stage);
    C(tls_init == 42 && tls_zero == 7 && errno != 19);
    stage = 4; ++tls_init; C(atexit(clean) == 0); SAY("main");
    return 23;
}
