/* dlopen of a damaged object: which file, then patches: place (2 bytes), what,
 * and a value of 1, 2, 4 or 8 bytes. run.py makes the files from tests/loader. */
#define _GNU_SOURCE
#include <dlfcn.h>
#include <elf.h>
#include <fcntl.h>
#include <stdio.h>
#include <stdlib.h>
#include <sys/mman.h>
#include <unistd.h>
#include "fuzz.h"

const char *const fuzz_words[] = {"\xff\xff\xff\xff\xff\xff\xff\xff", "\0\x10", "\xf0\xff\xff\xff\xff\xff\xff\x7f", 0};
const size_t fuzz_max = 100;
static unsigned char good[2][1 << 16];
static size_t size[2];
static int file;
static char path[64];
static unsigned long low, high;     /* the C library in memory */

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
	low = high = (unsigned long)i.dli_fbase;
	const Elf64_Ehdr *e = i.dli_fbase;
	const Elf64_Phdr *p = (void *)(low + e->e_phoff);
	for (int k = 0; k < e->e_phnum; k++) if (p[k].p_type == PT_LOAD && low + p[k].p_vaddr + p[k].p_memsz > high) high = low + p[k].p_vaddr + p[k].p_memsz;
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
	/* A damaged object can name any place as its code. That it dies there is not the fault of the loader. */
	if (!signal || (patches && (pc < low || pc >= high) && pc)) return;
	put_int("signal", signal), put_int("pc in libc.so", pc - low), put_int("address", address);
	/* The engine sees the end of a worker. */
	abort();
}
