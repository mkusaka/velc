/* What the library computes from the page size of the kernel. The program runs
   itself with another AT_PAGESZ, which a tracer writes before the first
   instruction. The kernel below still has small pages, so this shows the
   arithmetic and not what a kernel with large pages refuses. */
#define ERRNO_ON_FAILURE 1
#include "gaps.h"
#include <elf.h>
#include <malloc.h>
#include <pthread.h>
#include <sys/auxv.h>
#include <sys/mman.h>
#include <sys/ptrace.h>
#include <sys/uio.h>
#include <sys/user.h>

static size_t page;
static int fds[2];
/* Whether the kernel can read the byte. */
static int there(const char *p)
{
	int r = write(fds[1], p, 1) == 1;
	char c;
	if (r) read(fds[0], &c, 1);
	return r;
}
static void *stack(void *arg)
{
	size_t *want = arg;
	pthread_attr_t a;
	size_t size, guard;
	void *low;
	R("getattr", pthread_getattr_np(pthread_self(), &a));
	pthread_attr_getstack(&a, &low, &size);
	pthread_attr_getguardsize(&a, &guard);
	/* The mapping starts at a small page, so musl opens a part of the guard. */
	printf("stack %zu guard %zu: enough %d, guard %zu, low byte %d, first of the guard %d\n", want[0], want[1],
		size >= want[0], guard, there(low), there((char *)low - guard));
	return 0;
}
static void threads(void)
{
	static const size_t sizes[] = {2048, 4096, 65536, 131072, 200000}, guards[] = {1, 4096, 8192, 65537};
	pthread_t t;
	for (int i = 0; i < 5; i++) for (int k = 0; k < 4; k++) {
		size_t want[2] = {sizes[i] < 8192 ? 8192 + sizes[i] : sizes[i], guards[k]};
		pthread_attr_t a;
		pthread_attr_init(&a);
		pthread_attr_setstacksize(&a, want[0]);
		pthread_attr_setguardsize(&a, want[1]);
		int e = pthread_create(&t, &a, stack, want);
		if (e) printf("create = %d\n", e);
		else pthread_join(t, 0);
	}
}
static void protection(void)
{
	static const struct { long at; size_t n; } cases[] = {
		{0, 1}, {1, 1}, {4096, 1}, {5000, 10}, {0, 4097}, {4096, 65536}, {65535, 2}, {65536, 65536}, {70000, 0}, {0, 0},
	};
	char *map = mmap(0, 1 << 20, PROT_READ | PROT_WRITE, MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
	map += -(uintptr_t)map & (page - 1);
	for (int i = 0; i < sizeof cases / sizeof *cases; i++) {
		R("mprotect", mprotect(map + 2 * page + cases[i].at, cases[i].n, PROT_NONE));
		printf("at %ld for %zu:", cases[i].at, cases[i].n);
		int before = -1;
		for (size_t k = 0; k < 8 * 65536; k += 4096) {
			int now = there(map + k);
			if (now != before) printf(" %d from %zu", now, k);
			before = now;
		}
		putchar('\n');
		mprotect(map, 8 * 65536, PROT_READ | PROT_WRITE);
	}
}
static void child(void)
{
	page = getauxval(AT_PAGESZ);
	pipe(fds);
	printf("page %zu %ld %d\n", page, sysconf(_SC_PAGESIZE), getpagesize());
	for (int n = 1; n < 1 << 20; n *= 7) printf("valloc %d: %d\n", n, (int)((uintptr_t)valloc(n) % page));
	pthread_attr_t a;
	void *low;
	size_t size;
	R("main", pthread_getattr_np(pthread_self(), &a));
	pthread_attr_getstack(&a, &low, &size);
	printf("main: whole pages %d %d, more than one %d, holds a local %d\n", (uintptr_t)low % page == 0, size % page == 0,
		size > page, (char *)&a >= (char *)low && (char *)&a < (char *)low + size);
	threads();
	protection();
}
int main(int argc, char **argv)
{
	static const long sizes[] = {4096, 16384, 65536};
	if (argc > 1) return child(), 0;
	for (int i = 0; i < 3; i++) {
		printf("== %ld\n", sizes[i]);
		fflush(stdout);
		pid_t pid = fork();
		if (!pid) {
			ptrace(PTRACE_TRACEME, 0, 0, 0);
			execl("/proc/self/exe", argv[0], "child", (char *)0);
			_exit(9);
		}
		int status;
		waitpid(pid, &status, 0);
		struct user_regs_struct regs;
		struct iovec v = {&regs, sizeof regs};
		R("registers", ptrace(PTRACE_GETREGSET, pid, NT_PRSTATUS, &v));
		long *at = (long *)regs.sp;
		at += 1 + ptrace(PTRACE_PEEKDATA, pid, at, 0) + 1;
		while (ptrace(PTRACE_PEEKDATA, pid, at++, 0));
		for (;; at += 2) {
			long kind = ptrace(PTRACE_PEEKDATA, pid, at, 0);
			if (kind == AT_PAGESZ) ptrace(PTRACE_POKEDATA, pid, at + 1, sizes[i]);
			if (!kind) break;
		}
		ptrace(PTRACE_DETACH, pid, 0, 0);
		waitpid(pid, &status, 0);
		printf("status %#x\n", status);
	}
}
