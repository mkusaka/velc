#include <stddef.h>
#include <stdint.h>

// Ordinary x86_64 ELF general dynamic and local dynamic access. A real
// initialized image, a large zero suffix, and a hidden static TLS module.
_Thread_local _Alignas(4096) unsigned long stamp = TAG;
_Thread_local _Alignas(512) unsigned char area[9191];
static _Thread_local unsigned long hidden = TAG*3;
static unsigned constructors;

__attribute__((constructor)) static void start(void) {
    ++constructors;
    stamp+=10;
    hidden+=11;
    area[9190]=12;
}
unsigned long *entry(void) {return &stamp;}
unsigned long *other(void) {return &hidden;}
unsigned char *buffer(void) {return area;}
unsigned count_init(void) {return constructors;}
