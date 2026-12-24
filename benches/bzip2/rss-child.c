#define _GNU_SOURCE
#include <errno.h>
#include <stdio.h>
#include <sys/resource.h>
#include <sys/wait.h>
#include <unistd.h>

int main(int argc, char *argv[])
{
    if (argc != 3) return 2;
    pid_t child = fork();
    if (child < 0) return 3;
    if (child == 0) {
        alarm(10);
        execl(argv[1], argv[1], argv[2], (char *)0);
        _exit(127);
    }
    struct rusage usage;
    int status;
    pid_t reaped;
    do {
        reaped = wait4(child, &status, 0, &usage);
    } while (reaped < 0 && errno == EINTR);
    if (reaped != child || !WIFEXITED(status) || WEXITSTATUS(status) != 0)
        return 4;
    if (fprintf(stderr,"wait4_rss_kib=%ld\n", usage.ru_maxrss) < 0) return 5;
    return 0;
}
