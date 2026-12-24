#define _POSIX_C_SOURCE 200809L
#include <errno.h>
#include <stdlib.h>
#include <unistd.h>
/* ELF entrypoints are intentionally not installed SDK declarations. */
extern void _init(void), _fini(void);
static void (*volatile start_hook)(void)=_init;
static void (*volatile end_hook)(void)=_fini;
static void mark(char c) { if (write(1,&c,1)!=1) _Exit(42); }
void fixture_init(void) { mark('I'); }
void fixture_fini(void) { mark('F'); }
__attribute__((constructor)) static void ctor(void) { mark('C'); }
__attribute__((destructor)) static void dtor(void) { mark('D'); }
static void cleanup(void) { mark('A'); }
int main(int argc, char **argv) {
    if (!start_hook || !end_hook || start_hook==end_hook || argc!=2) return 1;
    if (argv[1][0]=='b') {
        errno=17; start_hook(); end_hook(); if (errno!=17) return 2;
    }
    if (atexit(cleanup)) return 3;
    mark('M');
    return 23;
}
