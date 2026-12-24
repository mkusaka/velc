#ifndef VELC_LINK_H
#define VELC_LINK_H
#include <features.h>
#include <elf.h>
#include <stddef.h>
#define ElfW(T) Elf64_ ## T
struct link_map {
    Elf64_Addr l_addr;
    char *l_name;
    Elf64_Dyn *l_ld;
    struct link_map *l_next, *l_prev;
};
struct dl_phdr_info {
    Elf64_Addr dlpi_addr;
    const char *dlpi_name;
    const Elf64_Phdr *dlpi_phdr;
    Elf64_Half dlpi_phnum;
    unsigned long long dlpi_adds, dlpi_subs;
    size_t dlpi_tls_modid;
    void *dlpi_tls_data;
};
__VELC_BEGIN
int dl_iterate_phdr(int (*)(struct dl_phdr_info *, size_t, void *), void *);
__VELC_END
#endif
