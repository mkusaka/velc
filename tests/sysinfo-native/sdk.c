#include <sys/sysinfo.h>
#include <stddef.h>
const unsigned long layout[]={sizeof(struct sysinfo),__alignof__(struct sysinfo),SI_LOAD_SHIFT,
offsetof(struct sysinfo,loads),offsetof(struct sysinfo,totalram),offsetof(struct sysinfo,procs),
offsetof(struct sysinfo,totalhigh),offsetof(struct sysinfo,mem_unit),offsetof(struct sysinfo,__reserved)};
int (*s)(struct sysinfo *)=sysinfo;
int (*p)(void)=get_nprocs;
int (*c)(void)=get_nprocs_conf;
long (*r)(void)=get_phys_pages;
long (*a)(void)=get_avphys_pages;
