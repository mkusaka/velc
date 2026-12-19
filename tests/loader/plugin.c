#define _GNU_SOURCE 1
#include <dlfcn.h>
#include <unistd.h>
#include <stdlib.h>
#include <string.h>
#include <stdint.h>

int plugin_number = 7;
int plugin_init;
unsigned char plugin_bss[16639];
extern int visible_ping(int);
static int *const pinned = &plugin_number;
int *plugin_index = &plugin_number;

__attribute__((constructor(200))) static void prepare(void) {
    if (plugin_init != 0 || *pinned != 7 || plugin_bss[~0u % sizeof(plugin_bss)] != 0) _Exit(51);
    plugin_init = 1;
    (void)write(1,"c1\n",3);
}
__attribute__((constructor(201))) static void configure(void) {
    if (plugin_init != 1 || *plugin_index != 7) _Exit(52);
    for (size_t i=0;i<sizeof(plugin_bss);i++) if (plugin_bss[i]) _Exit(53);
    plugin_bss[sizeof(plugin_bss)-1] = 0x31;
    plugin_init = 2;
    (void)write(1,"c2\n",3);
}
__attribute__((destructor(200))) static void last(void) {
    if (plugin_init!=3) _Exit(54);
    (void)write(1,"d1\n",3);
}
__attribute__((destructor(201))) static void terminate(void) {
    if (plugin_init!=2) _Exit(55);
    plugin_init=3;
    (void)write(1,"d2\n",3);
}
int plugin_run(const char *s) {
    if(plugin_bss[sizeof(plugin_bss)-1]!=0x31 || plugin_init!=2) return -1;
    return visible_ping(*plugin_index) + (int)strlen(s);
}
