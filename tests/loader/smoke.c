#define _GNU_SOURCE
#include <errno.h>
#include <stdio.h>
#include <stdlib.h>
#include <stdint.h>
#include <string.h>
#include <sys/auxv.h>
#include <unistd.h>
static _Thread_local unsigned char padding[64] __attribute__((aligned(256)));
static _Thread_local unsigned long word __attribute__((aligned(128)))=0x13579bdf;
static int calls;
static int (*const volatile do_print)(const char *)=puts;
static char alphabet[]="dynamic";
static const char *const volatile part=alphabet+2;
__attribute__((constructor(201))) static void one(void) {
    if (!getauxval(AT_BASE) || !getauxval(AT_PHDR) || !getauxval(AT_ENTRY) ||
        calls || word!=0x13579bdf || padding[5] || padding[63] ||
        ((uintptr_t)padding%256) || ((uintptr_t)&word%128) || !getenv("VELC_TEST"))
        _Exit(61);
    padding[2]=42; word=45; calls=1;
}
__attribute__((constructor(202))) static void two(void) {
    if (calls!=1 || padding[2]!=42 || word!=45 || strcmp(part,"namic")) _Exit(62);
    calls=2;
}
__attribute__((destructor(201))) static void last(void) {
    if (calls!=4 || write(1,"last\n",5)!=5) _Exit(63);
}
__attribute__((destructor(202))) static void first(void) { if (calls++!=3) _Exit(64); }
int main(int argc,char **argv,char **env) {
    int check=42;
    if (argc!=2 || !argv || !argv[0] || (strcmp(argv[1],"probe") && strcmp(argv[1],"hold")) ||
        !env || !env[0] || !environ || !*environ || errno || calls!=2)
        return 65;
    if (!strcmp(argv[1],"hold")) {
        char b;
        if (write(1,"R",1)!=1 || read(0,&b,1)!=1 || b!='G') return 69;
    }
    unsigned char *q=calloc(37,1);
    if (!q || q[0] || q[36]) return 66;
    memcpy(q,alphabet,8);
    if (strcmp((char *)q,"dynamic") || !stdout || do_print((char *)q)<0 ||
        fprintf(stdout,"TLS=%lu;%d\n",word,check)!=10 || fflush(stdout))
        return 67;
    free(q);
    if (close(-1)!=-1 || errno!=EBADF) return 68;
    calls=3;
    return 41;
}
