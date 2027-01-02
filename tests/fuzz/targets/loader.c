/* dlopen of a damaged object: which file, then patches: place (2 bytes), what,
 * and a value of 1, 2, 4 or 8 bytes. run.py makes the files from tests/loader. */
#define _GNU_SOURCE
#include <dlfcn.h>
#include <elf.h>
#include <fcntl.h>
#include <stdio.h>
#include <stdlib.h>
#include <sys/auxv.h>
#include <sys/mman.h>
#include <unistd.h>
#include "fuzz.h"

const char *const fuzz_words[] = {"\xff\xff\xff\xff\xff\xff\xff\xff", "\0\x10", "\xf0\xff\xff\xff\xff\xff\xff\x7f", 0};
const size_t fuzz_max = 100;
static unsigned char good[2][1 << 16];
static size_t size[2];
static int file;
static char path[64];
static struct { unsigned long low, high; } libc, program, vdso;     /* in memory */

static void span(unsigned long base, unsigned long *low, unsigned long *high)
{
	const Elf64_Ehdr *e = (void *)base;
	const Elf64_Phdr *p = (void *)(base + e->e_phoff);
	*low = *high = base;
	for (int k = 0; k < e->e_phnum; k++) if (p[k].p_type == PT_LOAD && base + p[k].p_vaddr + p[k].p_memsz > *high) *high = base + p[k].p_vaddr + p[k].p_memsz;
}
/* Code that is there before a damaged object is loaded. */
static int own(unsigned long at)
{
	return (at >= libc.low && at < libc.high) || (at >= program.low && at < program.high) || (at >= vdso.low && at < vdso.high);
}

void fuzz_setup(void)
{
	static const char *const names[] = {"gnu.so", "both.so"};
	Dl_info i;
	for (int k = 0; k < 2; k++) {
		int f = open(names[k], O_RDONLY);
		if (f < 0 || (size[k] = read(f, good[k], sizeof *good)) < 1000 || size[k] == sizeof *good) abort();
		close(f);
	}
	if (!dladdr((void *)dlopen, &i)) abort();
	span((unsigned long)i.dli_fbase, &libc.low, &libc.high);
	if (!dladdr((void *)fuzz_setup, &i) || !getauxval(AT_SYSINFO_EHDR)) abort();
	span((unsigned long)i.dli_fbase, &program.low, &program.high);
	/* Its one segment starts at the header, whatever address it was linked at. */
	vdso.low = getauxval(AT_SYSINFO_EHDR), vdso.high = vdso.low + 0x2000;
	file = memfd_create("object", 0);
	snprintf(path, sizeof path, "/proc/self/fd/%d", file);
}
static void load(void)
{
	void *h = dlopen(path, RTLD_NOW | RTLD_LOCAL);
	put_int("loaded", !!h);
	if (!h) { put_int("a reason", !!dlerror()); return; }
	Dl_info i;
	void *a = dlsym(h, "answer");
	put_int("answer", !!a), put_int("not there", !!dlsym(h, "not_there"));
	if (a) put_int("dladdr", dladdr(a, &i));
	dlclose(h);
}
void fuzz_one(void)
{
	static unsigned char bad[1 << 16];
	unsigned which = byte() & 1;
	int patches = 0;
	memcpy(bad, good[which], size[which]);
	while (left() >= 4) {
		size_t at = byte(), width;
		at = (at | byte() << 8) % (size[which] - 8);
		unsigned what = byte();
		width = 1 << (what & 3);
		/* Most of what the loader reads are words, and headers and tables at the start. */
		if (what & 4) at &= ~7ul;
		if (what & 8) at %= 64 + 56 * 9;
		uint64_t v = 0, old;
		for (size_t i = 0; i < width; i++) v |= (uint64_t)byte() << 8 * i;
		memcpy(&old, bad + at, 8);
		if (what & 16) v += old;
		memcpy(bad + at, &v, width);
		patches++;
	}
	if (uncompared("loader-damaged", patches)) return;
	if (ftruncate(file, 0) || pwrite(file, bad, size[which], 0) != (ssize_t)size[which]) abort();
	unsigned long pc, address;
	int signal = in_child(load, &pc, &address);
	/* A damaged object can name any place as its code. That it dies there, or after that code ran,
	 * is not the fault of the loader: it can jump to 0 or call the C library with anything. */
	if (!signal || (patches && ((pc && !own(pc)) || leaves(load, own)))) return;
	put_int("signal", signal), put_int("pc in libc.so", pc - libc.low), put_int("address", address);
	/* The engine sees the end of a worker. */
	abort();
}
