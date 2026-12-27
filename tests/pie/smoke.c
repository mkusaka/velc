#define _GNU_SOURCE
#include <errno.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <link.h>
#include <sys/auxv.h>
#include <unistd.h>

static _Thread_local unsigned char zero[8] __attribute__((aligned(256)));
static _Thread_local unsigned long initialized __attribute__((aligned(128))) = 0x9483ab71;
static long datum = 25;
static long *const roptr = &datum;
static long *rwptr = &datum;
static const char payload[] = "bootstrap";
static const char *const references[] = {payload, payload + 2, payload + sizeof(payload) - 1};
static int started;
static int seen;
static int callback(struct dl_phdr_info *pi, size_t bytes, void *address) {
    if (++seen != 1 || bytes < sizeof(*pi) || !pi->dlpi_addr || pi->dlpi_phnum == 0 ||
        (uintptr_t)pi->dlpi_phdr != getauxval(AT_PHDR) ||
        pi->dlpi_phnum != getauxval(AT_PHNUM)) return 70;
    int contains = 0, has_tls = 0, has_relro = 0;
    for (size_t i=0; i<pi->dlpi_phnum; i++) {
        const Elf64_Phdr *p=pi->dlpi_phdr+i;
        uintptr_t begin=pi->dlpi_addr+p->p_vaddr;
        if (p->p_type==PT_INTERP) return 71;
        if (p->p_type==PT_GNU_RELRO) has_relro++;
        if (p->p_type==PT_LOAD && begin<=(uintptr_t)address &&
            (uintptr_t)address<begin+p->p_memsz) contains++;
        if (p->p_type==PT_TLS) has_tls++;
    }
#ifdef ANY_LAYOUT
    if (!has_relro) has_relro=1;
#endif
    if (has_tls!=1 || contains!=1 || has_relro!=1) return 72;
    return 0;
}
__attribute__((constructor)) static void ctor(void) {
    if (initialized!=0x9483ab71 || (uintptr_t)zero%256 || (uintptr_t)&initialized%128 ||
        zero[0] || zero[7] || roptr!=&datum || rwptr!=&datum || *rwptr!=25 ||
        strcmp(references[0],"bootstrap") || strcmp(references[1],"otstrap") ||
        *references[2] || getauxval(AT_BASE)!=0) _Exit(73);
    initialized=77; zero[2]=14; started=1;
}
__attribute__((destructor)) static void dtor(void) {
    if (write(1,"dtor\n",5)!=5) _Exit(74);
}
/* No one defines it. The linker makes a PLT, and a tag for its table, for the call that
 * never happens, as for __cxa_finalize in the crtbeginS.o of GCC. */
extern void nobody(void) __attribute__((weak));
static int execute(int x) {return x+34;}
static int (*volatile op)(int)=execute;
int main(int argc, char **argv) {
    if (!started || initialized!=77 || zero[2]!=14 || !rwptr || op(8)!=42 ||
        !argv || !argv[0] || argc<2 || !getenv("PIE_PROBE")) return 75;
    if (nobody) nobody();
    int result=dl_iterate_phdr(callback,&datum);
    if(result || seen!=1) return result?result:76;
    void *allocation=malloc(511);
    if (!allocation) return 77;
    memset(allocation,0x81,511);
    if (((unsigned char*)allocation)[510]!=0x81) return 78;
    free(allocation);
    errno=0;
    if(close(-1)!=-1 || errno!=EBADF) return 79;
    if (!strcmp(argv[1],"probe")) {
        char in=0;
        if (write(1,"R",1)!=1 || read(0,&in,1)!=1 || in!='G') return 81;
    }
    if (write(1,"static PIE\n",11)!=11) return 80;
    return 39;
}
