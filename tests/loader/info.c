#define _GNU_SOURCE
#include <link.h>
#include <dlfcn.h>
#include <errno.h>
#include <sys/auxv.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <unistd.h>

static _Thread_local volatile int cell = 81;
static uintptr_t app_base, libc_base, vdso_base;
static const char *app_name, *libc_name;
static int count, stop;
static int observe(struct dl_phdr_info *p, size_t n, void *opaque) {
    if (!p || n != sizeof *p || !p->dlpi_phnum || !p->dlpi_name ||
        p->dlpi_adds || p->dlpi_subs || opaque != &count) return 101;
    int interp=0, writable=0, relro=0, text=0;
    for (size_t i=0;i<p->dlpi_phnum;i++) {
        const ElfW(Phdr) *q=&p->dlpi_phdr[i];
        interp += q->p_type==PT_INTERP;
        relro += q->p_type==PT_GNU_RELRO;
        if (q->p_type==PT_LOAD && (q->p_flags&2)) writable++;
        if (q->p_type==PT_LOAD && (q->p_flags&1)) text++;
    }
    if (++count==1) {
        if (interp!=1 || writable!=1 || !text || !relro ||
            p->dlpi_addr==0 || (uintptr_t)p->dlpi_phdr!=getauxval(AT_PHDR) ||
            p->dlpi_phnum!=getauxval(AT_PHNUM) || p->dlpi_tls_modid!=1 ||
            !p->dlpi_tls_data || *(int *)p->dlpi_tls_data!=81 ||
            strcmp(p->dlpi_name,app_name)) return 102;
        app_base=p->dlpi_addr;
    } else if (count==2) {
        if (interp || writable!=1 || !text || !relro || p->dlpi_addr!=libc_base ||
            p->dlpi_tls_modid || p->dlpi_tls_data || !*p->dlpi_name) return 103;
        libc_name=p->dlpi_name;
    } else if (count==3 && vdso_base) {
        if (p->dlpi_addr != vdso_base || p->dlpi_tls_modid ||
            p->dlpi_tls_data || *p->dlpi_name || !text) return 104;
    } else return 105;
    return count==stop ? 42 : 0;
}

static int check(const void *p, const char *name, uintptr_t base, const char *symbol,
                 const void *start) {
    Dl_info d={0};
    if (!dladdr(p,&d) || !d.dli_fname || strcmp(d.dli_fname,name) ||
        (uintptr_t)d.dli_fbase!=base || d.dli_saddr!=start) return 1;
    return symbol ? (!d.dli_sname || strcmp(symbol,d.dli_sname)) : d.dli_sname!=NULL;
}
int main(int argc,char **argv) {
    if (argc!=2 || strcmp(argv[1],"probe") || cell!=81) return 71;
    app_name=argv[0];
    libc_base=getauxval(AT_BASE);
    vdso_base=getauxval(33);
    const int first=dl_iterate_phdr(observe,&count);
    if (first) return first;
    if (!libc_base || count!=(vdso_base?3:2)) return 72;
    for(stop=1;stop<=(vdso_base?3:2);stop++){
        count=0;
        if (dl_iterate_phdr(observe,&count)!=42 || count!=stop) return 73;
    }
    if (check(&puts,libc_name,libc_base,"puts",&puts) ||
        check((const char *)(uintptr_t)&puts+1,libc_name,libc_base,"puts",&puts) ||
        check(&stdout,libc_name,libc_base,"stdout",&stdout) ||
        check(&main,app_name,app_base,NULL,NULL) ||
        check((void *)libc_base,libc_name,libc_base,NULL,NULL)) return 74;
    if (vdso_base && check((void *)vdso_base,"",0,NULL,NULL)) return 75;
    Dl_info unknown={0};
    if (dladdr(NULL,&unknown)) return 76;
    if (write(1,"images\n",7)!=7) return 77;
    return 42;
}
