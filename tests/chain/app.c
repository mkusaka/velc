#define _GNU_SOURCE
#include <dlfcn.h>
#include <link.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>
typedef int (*call)(void);
static int events;
void chain_event(int next) { events = events * 10 + next; }
void chain_fini(int id) {
    static const char leaf[] = "leaf fini\n", outer[] = "outer fini\n";
    if (id==1) (void)write(1,leaf,sizeof leaf-1);
    else (void)write(1,outer,sizeof outer-1);
}
static int count_loaded(struct dl_phdr_info *info, size_t n, void *p) {
    (void)n;
    const char *leaf=strrchr(info->dlpi_name, '/');
    leaf=leaf ? leaf+1 : info->dlpi_name;
    if (!strncmp(leaf,"chain-",6)) ++*(int *)p;
    return 0;
}
static int exact_owner(void *address, const char *part) {
    Dl_info info;
    return dladdr(address,&info) && strstr(info.dli_fname,part);
}
static int mapped(int wanted) {
    char line[4096];
    int bits=0;
    FILE *maps=fopen("/proc/self/maps","r");
    if (!maps) return 0;
    while (fgets(line,sizeof line,maps)) {
        const char *path=strrchr(line,'/');
        if (!path) continue;
        if (!strncmp(path,"/chain-outer.so",15)) bits|=1;
        if (!strncmp(path,"/chain-leaf.so",14)) bits|=2;
        if (!strncmp(path,"/chain-bad.so",13)) bits|=4;
        if (!strncmp(path,"/chain-extra.so",15)) bits|=8;
    }
    int ok=!ferror(maps) && bits==wanted;
    return fclose(maps)==0 && ok;
}
static int failed_cleanly(const char *path) {
    int count=0;
    if (dlopen(path,RTLD_NOW|RTLD_LOCAL) || !dlerror() || events) return 0;
    dl_iterate_phdr(count_loaded,&count);
    return count==0 && mapped(0);
}
int main(int n, char **v) {
    if (n != 6) return 20;
    if (getenv("VELC_PRELOAD_MODE")) {
        if (!dlopen(v[2],RTLD_NOW|RTLD_LOCAL) || events!=1 || !mapped(2)) return 33;
    } else {
        if (rename(v[2],v[3])) return 31;
        int missing=failed_cleanly(v[1]);
        if (rename(v[3],v[2]) || !missing) return 31;
        if (!failed_cleanly(v[4])) return 32;
    }
    void *h = dlopen(v[1], RTLD_NOW | RTLD_LOCAL);
    if (!h || events!=12 || !mapped(3)) return 21;
    call outer = (call)dlsym(h, "chain_outer");
    call leaf = (call)dlsym(h, "chain_leaf");
    if (!outer || !leaf || outer() != 42 || leaf() != 41) return 22;
    if (!exact_owner((void *)outer, "chain-outer.so") || !exact_owner((void *)leaf,"chain-leaf.so")) return 27;
    if (dlsym(RTLD_DEFAULT, "chain_leaf") || !dlerror()) return 23;
    if (dlclose(h)) return 24;
    h = dlopen(v[1], RTLD_NOW | RTLD_GLOBAL);
    if (!h || !dlsym(RTLD_DEFAULT, "chain_leaf") || events!=12) return 25;
    // The same dependency through a longer search path.
    if (!dlopen(v[5],RTLD_NOW|RTLD_LOCAL) || events!=122 || !mapped(11)) return 30;
    static const char out[] = "dependency order, handle scope, rollback and promotion matched\n";
    return write(1, out, sizeof out - 1) == sizeof out - 1 ? 0 : 26;
}
