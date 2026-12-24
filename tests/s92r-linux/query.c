#define _GNU_SOURCE
#include <errno.h>
#include <stdio.h>
#include <string.h>
#include <sys/personality.h>
#include <sys/prctl.h>
#include <sys/syscall.h>
#include <sys/wait.h>
#include <unistd.h>

/* Pinned x86-64 ELF exports arch_prctl without an installed declaration. */
extern int arch_prctl(int, unsigned long);

static int tls_check(int option)
{
    unsigned long wrapped[3] = {51, 0, 73}, direct = 0;
    if (syscall(SYS_arch_prctl, (long)option, (unsigned long)&direct, 0UL, 0UL, 0UL, 0UL) != 0) return 1;
    errno = EDOM;
    if (arch_prctl(option, (unsigned long)&wrapped[1]) != 0 || errno != EDOM) return 2;
    if (wrapped[0] != 51 || wrapped[2] != 73 || wrapped[1] != direct) return 3;
    return 0;
}

static int read_name(char *name)
{
    return prctl(PR_GET_NAME, (unsigned long)name, 0UL, 0UL, 0UL);
}

static int name_child(void)
{
    struct { unsigned char before; char name[16]; unsigned char after; } x = {51,{0},73};
    static const char wanted[] = "velc-s92-child-long";
    errno = EDOM;
    if (prctl(PR_SET_NAME, (unsigned long)wanted, 0UL, 0UL, 0UL) != 0 || errno != EDOM)
        return 4;
    errno = EDOM;
    if (read_name(x.name) != 0 || errno != EDOM) return 5;
    if (x.before != 51 || x.after != 73 || memcmp(x.name, wanted, 15) || x.name[15] != 0)
        return 6;
    return 0;
}

int main(void)
{
    /* Query only, including the documented unsigned-long sentinel. */
    errno = EDOM;
    /* Keep the independent x86-64 ordinal explicit: the subset SDK does
       not yet publish all Linux SYS_* aliases. */
    long direct = syscall(135L, 0xffffffffUL, 0UL, 0UL, 0UL, 0UL, 0UL);
    if (direct < 0 || errno != EDOM) return 7;
    errno = EDOM;
    if (personality(0xffffffffUL) != direct || errno != EDOM) return 8;
    /* x86 ARCH_GET_FS, ARCH_GET_GS; never change either register. */
    int err = tls_check(0x1003);
    if (!err) err = tls_check(0x1004);
    if (err) return 10 + err;
    char before[16] = {0}, after[16] = {0};
    if (read_name(before) != 0) return 14;
    pid_t pid = fork();
    if (pid < 0) return 15;
    if (pid == 0) _exit(name_child());
    int st;
    if (waitpid(pid, &st, 0) != pid || !WIFEXITED(st)) return 16;
    if (WEXITSTATUS(st) != 0) return 20 + WEXITSTATUS(st);
    if (read_name(after) != 0 || memcmp(before, after, sizeof(before))) return 17;
    return puts("PASS prctl private child name, arch_prctl GET-only and personality query") < 0;
}
