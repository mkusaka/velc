#ifndef VELC_SYS_SYSINFO_H
#define VELC_SYS_SYSINFO_H
#include <features.h>
#define SI_LOAD_SHIFT 16
struct sysinfo {
    unsigned long uptime, loads[3];
    unsigned long totalram, freeram, sharedram, bufferram, totalswap, freeswap;
    unsigned short procs, pad;
    unsigned long totalhigh, freehigh;
    unsigned mem_unit;
    char __reserved[256];
};
__VELC_BEGIN
int sysinfo(struct sysinfo *);
int get_nprocs_conf(void);
int get_nprocs(void);
long get_phys_pages(void);
long get_avphys_pages(void);
__VELC_END
#endif
