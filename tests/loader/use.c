#define _GNU_SOURCE 1
#include <string.h>
#include <stdio.h>
#include <stdlib.h>
#include <stdint.h>
#include <unistd.h>
#include <link.h>
#include <dlfcn.h>
int visible_ping(int x) {return 44+x;}
#define REQUIRE(e) do { if(!(e)) {const char *s = dlerror(); fprintf(stderr,"line %d: %s: %s\n",__LINE__,#e,s?s:"-"); return __LINE__;} } while(0)
struct hit { uintptr_t base; const char *path; int found; };
static int visit(struct dl_phdr_info *p, size_t n, void *v) {
    struct hit *h=v;
    if(p->dlpi_addr == h->base) {
        if(n < sizeof(*p) || !p->dlpi_phdr || !p->dlpi_phnum || strcmp(p->dlpi_name,h->path)) return 70;
        h->found++;
    }
    return 0;
}
static void final(void) {
    (void)write(1,"main-final\n",11);
}
int main(int argc,char **argv) {
    REQUIRE((argc==4||argc==5) && atexit(final)==0);
    for (int i=0; i<36; i++) {
        REQUIRE(!dlopen(argv[3],RTLD_NOW) && dlerror() && !dlerror());
        REQUIRE(!dlopen(argv[3],RTLD_NOLOAD|RTLD_NOW) && dlerror() && !dlerror());
    }
    const char *path=argv[1];
    REQUIRE(!dlopen(path,RTLD_NOLOAD|RTLD_NOW) && dlerror() && !dlerror());
    void *p=dlopen(path,RTLD_NOW|RTLD_LOCAL);
    REQUIRE(p && !dlerror());
    REQUIRE(p==dlopen(path,RTLD_NOLOAD|RTLD_NOW));
    REQUIRE(p==dlopen(argv[2],RTLD_NOW));
    struct link_map *m=NULL;
    REQUIRE(!dlinfo(p,RTLD_DI_LINKMAP,&m)&&m==(void *)p&&m->l_addr&&m->l_ld&&m->l_prev&&m->l_prev->l_next==m);
    REQUIRE(!strcmp(m->l_name,path));
    int (*fn)(const char *) = (int (*)(const char *))dlsym(p,"plugin_run");
    int *x=dlsym(p,"plugin_number");
    REQUIRE(fn&&x&&*x==7 && fn("abc")==54);
    *x=30;
    REQUIRE(fn("hello")==79);
    REQUIRE(!dlsym(RTLD_DEFAULT,"plugin_run")&&dlerror()&&!dlerror());
    REQUIRE(dlsym(p,"strlen")==strlen);
    Dl_info o={0};
    REQUIRE(dladdr((void *)fn,&o) && (uintptr_t)o.dli_fbase==m->l_addr && !strcmp(o.dli_fname,path));
    REQUIRE(o.dli_saddr==(void *)fn && !strcmp(o.dli_sname,"plugin_run"));
    struct hit h={m->l_addr,path,0};
    REQUIRE(!dl_iterate_phdr(visit,&h)&&h.found==1);
    REQUIRE(p==dlopen(path,RTLD_NOW|RTLD_GLOBAL));
    REQUIRE(dlsym(RTLD_DEFAULT,"plugin_run")== (void *)fn);
    for(int i=0;i<4;i++) REQUIRE(!dlclose(p));
    REQUIRE(fn("")==74 && p==dlopen(path,RTLD_NOW|RTLD_NOLOAD));
    REQUIRE(!dlclose(p));
    if (argc==5) {
        char input=0;
        REQUIRE(write(1,"R",1)==1 && read(0,&input,1)==1 && input=='G');
    }
    (void)write(1,"passed\n",7);
    return 0;
}
