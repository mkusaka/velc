/* bench                         the case names
 * bench CASE THREADS N SAMPLES  nanoseconds per call of each sample of N calls
 * bench CASE THREADS trace      a few calls, and then one between two calls of mark()
 * With THREADS 2 another thread exists and sleeps. One object is linked with each C library. */
#define _GNU_SOURCE
#include <pthread.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <time.h>
#include <unistd.h>

#define FILE_SIZE (1 << 20)
static FILE *null, *memory;
static char data[8192], line[1001];
static volatile uint64_t sink;

__attribute__((noinline)) void mark(void) { __asm__ volatile("" ::: "memory"); }

#define WRITES(name, call) static uint64_t name(long n, long a) { uint64_t r = 0; (void)a; while (n--) r += call; return r; }
/* The files of all libraries have the same size, so the calls that start again are the same too. */
#define READS(name, call, none) static uint64_t name(long n, long a) { uint64_t r = 0; (void)a; while (n--) { \
	__typeof__(call) got = call; if (__builtin_expect(got == none, 0)) rewind(memory); r += (uint64_t)got; } return r; }

WRITES(b_fwrite, fwrite(data, 1, a, null))
WRITES(b_fwrite_unlocked, fwrite_unlocked(data, 1, a, null))
WRITES(b_fputs, fputs(line + 1000 - a, null))
WRITES(b_putc, putc('x', null))
WRITES(b_fputc, fputc('x', null))
WRITES(b_printf, printf("%d", 12345))
static uint64_t b_snprintf(long n, long a) { char s[64]; uint64_t r = 0; (void)a; while (n--) r += snprintf(s, sizeof s, "%d %s", 12345, "value"); return r; }
READS(b_getc, getc(memory), EOF)
READS(b_fgetc, fgetc(memory), EOF)
READS(b_fgets, fgets(data, 256, memory), NULL)
READS(b_fgets_unlocked, fgets_unlocked(data, 256, memory), NULL)
READS(b_fread, fread(data, 1, a, memory), 0)
READS(b_fread_unlocked, fread_unlocked(data, 1, a, memory), 0)

static const struct { const char *name; uint64_t (*run)(long, long); long a; } CASES[] = {
	{"fwrite/1", b_fwrite, 1}, {"fwrite/16", b_fwrite, 16}, {"fwrite/100", b_fwrite, 100}, {"fwrite/4096", b_fwrite, 4096},
	{"fwrite_unlocked/16", b_fwrite_unlocked, 16}, {"fputs/20", b_fputs, 20}, {"fputs/100", b_fputs, 100}, {"fputs/1000", b_fputs, 1000},
	 {"putc", b_putc, 0}, {"fputc", b_fputc, 0},
	{"getc", b_getc, 0}, {"fgetc", b_fgetc, 0}, {"fgets/32", b_fgets, 0}, {"fgets_unlocked/32", b_fgets_unlocked, 0},
	{"fread/16", b_fread, 16}, {"fread/4096", b_fread, 4096}, {"fread_unlocked/16", b_fread_unlocked, 16},
	{"printf/%d", b_printf, 0}, {"snprintf/%d_%s", b_snprintf, 0},
};
#define COUNT (sizeof CASES / sizeof *CASES)

static void *sleeper(void *unused) { (void)unused; for (;;) pause(); }
static void need(int ok) { if (!ok) { perror("bench"); exit(2); } }

int main(int argc, char **argv)
{
	size_t c = 0;
	pthread_t t;
	if (argc < 4) {
		for (; c < COUNT; c++) puts(CASES[c].name);
		return 0;
	}
	while (c < COUNT && strcmp(CASES[c].name, argv[1])) c++;
	need(c < COUNT);
	int out = dup(1), fd = memfd_create("bench", 0);
	need(out >= 0 && fd >= 0 && !ftruncate(fd, FILE_SIZE));
	char *text = mmap(NULL, FILE_SIZE, PROT_READ | PROT_WRITE, MAP_SHARED, fd, 0);
	need(text != MAP_FAILED);
	for (size_t i = 0; i < FILE_SIZE; i++) text[i] = i % 32 == 31 ? '\n' : 'a' + i % 26;
	need(!munmap(text, FILE_SIZE));
	memset(data, 'd', sizeof data);
	memset(line, 'l', sizeof line - 1);
	if (atoi(argv[2]) == 2) need(!pthread_create(&t, NULL, sleeper, NULL));
	need((null = fopen("/dev/null", "w")) != NULL && (memory = fdopen(fd, "r")) != NULL && freopen("/dev/null", "w", stdout) != NULL);
	if (argc == 4) {
		sink += CASES[c].run(5, CASES[c].a);
		mark();
		sink += CASES[c].run(1, CASES[c].a);
		mark();
		_exit(0);
	}
	long n = atol(argv[3]);
	int samples = atoi(argv[4]);
	sink += CASES[c].run(n / 4 + 1, CASES[c].a);
	while (samples--) {
		struct timespec a, b;
		clock_gettime(CLOCK_MONOTONIC, &a);
		sink += CASES[c].run(n, CASES[c].a);
		clock_gettime(CLOCK_MONOTONIC, &b);
		dprintf(out, "%.3f\n", ((b.tv_sec - a.tv_sec) * 1e9 + (b.tv_nsec - a.tv_nsec)) / n);
	}
	_exit(0);
}
