/* The dynamic loading functions in a static program. */
#include "gaps.h"
#include <dlfcn.h>
#include <link.h>
#include <pthread.h>

__thread int counter = 7;
static __thread char wide[3] __attribute__((aligned(64)));
extern char __ehdr_start[];

static int seen(struct dl_phdr_info *i, size_t size, void *data)
{
	int load = 0, tls = 0, inside = 0;
	for (int k = 0; k < i->dlpi_phnum; k++) {
		const ElfW(Phdr) *p = i->dlpi_phdr + k;
		uintptr_t at = i->dlpi_addr + p->p_vaddr;
		load += p->p_type == PT_LOAD;
		tls += p->p_type == PT_TLS;
		inside += p->p_type == PT_LOAD && (uintptr_t)seen - at < p->p_memsz;
	}
	printf("%s size %zu load %d tls %d inside %d adds %llu subs %llu module %zu\n", i->dlpi_name, size, load > 0, tls,
	       inside, i->dlpi_adds, i->dlpi_subs, i->dlpi_tls_modid);
	char *image = i->dlpi_tls_data;
	printf("tls %d\n", image && (char *)&counter >= image && (char *)&counter - image < 4096 && (char *)wide >= image);
	return *(int *)data;
}

static void *thread(void *p)
{
	S("fresh", dlerror());
	R("open", dlopen("x", RTLD_NOW) != 0);
	int result = 9;
	R("iterate", dl_iterate_phdr(seen, &result));
	return 0;
}

int main(int argc, char **argv)
{
	int result = -3;
	Dl_info info;
	void *out = &result;
	memset(&info, 0x55, sizeof info);
	S("fresh", dlerror());
	R("open", dlopen("libc.so", RTLD_NOW) != 0);
	S("text", dlerror());
	S("again", dlerror());
	R("open", dlopen(0, RTLD_LAZY) != 0);
	S("text", dlerror());
	void *handles[] = {RTLD_DEFAULT, RTLD_NEXT, (void *)0x1230, 0};
	for (int i = 0; i < 3; i++) {
		const char *names[] = {"main", "printf", "", "a name with %s and %n"};
		for (int k = 0; k < 4; k++) {
			R("sym", dlsym(handles[i], names[k]) != 0);
			S("text", dlerror());
		}
		R("close", dlclose(handles[i]));
		S("text", dlerror());
		R("info", dlinfo(handles[i], RTLD_DI_LINKMAP, &out));
		S("text", dlerror());
		R("info", dlinfo(handles[i], 5, &out));
		S("text", dlerror());
	}
	printf("out %d\n", out == &result);
	R("addr", dladdr((void *)main, &info));
	S("text", dlerror());
	R("addr", dladdr(0, &info));
	printf("left %d\n", info.dli_fname == (void *)0x5555555555555555);
	R("iterate", dl_iterate_phdr(seen, &result));
	pthread_t t;
	dlopen("main", RTLD_NOW);
	for (int i = 0; i < 3; i++) {
		pthread_create(&t, 0, thread, 0);
		pthread_join(t, 0);
	}
	S("kept", dlerror());
	return 0;
}
