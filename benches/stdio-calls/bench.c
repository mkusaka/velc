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
#include <wchar.h>

#define FILE_SIZE (1 << 20)
static FILE *null, *memory;
#define MAX_LINE 10000
static char data[MAX_LINE], line[MAX_LINE + 1];
static volatile uint64_t sink;

__attribute__((noinline)) void mark(void) { __asm__ volatile("" ::: "memory"); }

#define WRITES(name, call) static uint64_t name(long n, long a) { uint64_t r = 0; (void)a; while (n--) r += call; return r; }
/* The files of all libraries have the same size, so the calls that start again are the same too. */
#define READS(name, call, none) static uint64_t name(long n, long a) { uint64_t r = 0; (void)a; while (n--) { \
	__typeof__(call) got = call; if (__builtin_expect(got == none, 0)) rewind(memory); r += (uint64_t)got; } return r; }

WRITES(b_fwrite, fwrite(data, 1, a, null))
WRITES(b_fwrite_unlocked, fwrite_unlocked(data, 1, a, null))
WRITES(b_fputs, fputs(line + MAX_LINE - a, null))
WRITES(b_puts, puts(line + MAX_LINE - a))
/* Some headers declare strlen pure. Measure one scan per iteration. */
static uint64_t b_strlen(long n, long a) {
	uint64_t r = 0;
	while (n--) {
		__asm__ volatile("" ::: "memory");
		r += strlen(line + MAX_LINE - a);
	}
	return r;
}
WRITES(b_flush, fflush(null))
WRITES(b_write_flush, (fwrite(data, 1, a, null), fflush(null)))
WRITES(b_putc, putc('x', null))
WRITES(b_fputc, fputc('x', null))
WRITES(b_printf, printf("%d", 12345))
static uint64_t b_snprintf(long n, long a) { char s[64]; uint64_t r = 0; (void)a; while (n--) r += snprintf(s, sizeof s, "%d %s", 12345, "value"); return r; }
#define FORMATS(name, ...) static uint64_t name(long n, long a) { char s[256]; uint64_t r = 0; (void)a; while (n--) r += snprintf(s, sizeof s, __VA_ARGS__); return r; }
FORMATS(b_text, "%s: %-10s|%c", "name", "value", 'x')
FORMATS(b_padded, "%08x %+6d %-12ld|", 0xbeef, 42, 123456789L)
FORMATS(b_places, "%2$s %1$d", 12345, "value")
FORMATS(b_real, "%g", 3.25)
FORMATS(b_fixed, "%.2f", 1234.5678)
static uint64_t b_asprintf(long n, long a) { uint64_t r = 0; (void)a; while (n--) { char *s; r += asprintf(&s, "%d %s", 12345, "value"); free(s); } return r; }
static uint64_t b_swprintf(long n, long a) { wchar_t s[64]; uint64_t r = 0; (void)a; while (n--) r += swprintf(s, 64, L"%d %ls %s", 12345, L"value", "text"); return r; }
#define SCANS(name, text, ...) static uint64_t name(long n, long a) { char s[64]; int i, j; double d; long double x; uint64_t r = 0; (void)a; (void)s; (void)i; (void)j; (void)d; (void)x; \
	while (n--) r += sscanf(text, __VA_ARGS__); return r; }
SCANS(b_scan_int, "12 -345", "%d %d", &i, &j)
SCANS(b_scan_word, "some words", "%63s", s)
SCANS(b_scan_real, "3.25", "%lf", &d)
SCANS(b_scan_exp, "1.2345678901234567e-203", "%lf", &d)
SCANS(b_scan_extended, "-123.375e-12", "%Lf", &x)
SCANS(b_scan_hex, "0x1.2345p+17", "%Lf", &x)
SCANS(b_scan_hex_narrow, "0x1.2345p+17", "%lf", &d)
SCANS(b_scan_ring_long, "1.23456789012345678901234567e-321", "%lf", &d)
SCANS(b_scan_suppressed, "16777217.5", "%*f%n", &i)
#define FILE_SCAN(name, call, type, fmt) static uint64_t name(long n, long a) { \
    type v; uint64_t r = 0; (void)a; while (n--) { \
        int got = call(memory, fmt, &v); if (got == EOF) rewind(memory); r += (uint64_t)got; \
    } return r; }
FILE_SCAN(b_fscan_real, fscanf, double, "%lf")
FILE_SCAN(b_fscan_hex, fscanf, long double, "%Lf")
FILE_SCAN(b_fscan_suppressed, fscanf, int, "%*f%n")
FILE_SCAN(b_fwscan_real, fwscanf, double, L"%lf")
FILE_SCAN(b_fscan_extended, fscanf, long double, "%Lf")
static const char *const numeric[] = {
    "3.25 ", "1.2345678901234567e-203 ", "0x1.2345p+17 ", "16777217.5 ",
    "-123.375e-12 ", "1.23456789012345678901234567e-321 "
};
#define CONVERSION(name, type, call, text) static uint64_t name(long n, long a) { \
    volatile type result = 0; (void)a; while (n--) result = call(text, NULL); return result != 0; }
CONVERSION(b_strtod_fraction, double, strtod, "1.2345")
CONVERSION(b_strtod_positive, double, strtod, "12345e30")
CONVERSION(b_strtod_long, double, strtod, "1.2345678901234567890123456789e-46")
CONVERSION(b_strtod_tiny, double, strtod, "1.2345678901234567e-310")
CONVERSION(b_strtold_fraction, long double, strtold, "1.2345")
CONVERSION(b_strtold_long, long double, strtold, "1.2345678901234567890123456789e-46")
CONVERSION(b_wcstod_fraction, double, wcstod, L" 1.2345")
SCANS(b_scan_set, "key=value;", "%31[a-z]=%31[^;]", s, s + 32)
static uint64_t b_swscanf(long n, long a) { wchar_t s[64]; int i; uint64_t r = 0; (void)a; while (n--) r += swscanf(L"12 word", L"%d %63ls", &i, s); return r; }
/* A line has 31 letters. */
READS(b_fscanf, fscanf(memory, "%255s", data), EOF)
READS(b_fwscanf, fwscanf(memory, L"%255s", data), EOF)
READS(b_getc, getc(memory), EOF)
READS(b_fgetc, fgetc(memory), EOF)
READS(b_fgets, fgets(data, 256, memory), NULL)
READS(b_fgets_unlocked, fgets_unlocked(data, 256, memory), NULL)
READS(b_fread, fread(data, 1, a, memory), 0)
READS(b_fread_unlocked, fread_unlocked(data, 1, a, memory), 0)

static const struct { const char *name; uint64_t (*run)(long, long); long a; } CASES[] = {
#define SIZES(name, fn) {name "/1", fn, 1}, {name "/10", fn, 10}, {name "/100", fn, 100}, \
	{name "/1000", fn, 1000}, {name "/10000", fn, MAX_LINE}
#define OUTPUT(prefix) SIZES(prefix "fwrite", b_fwrite), SIZES(prefix "fputs", b_fputs), \
	SIZES(prefix "puts", b_puts), SIZES(prefix "fwrite+fflush", b_write_flush), \
	{prefix "putc", b_putc, 0}, {prefix "fputc", b_fputc, 0}, {prefix "fflush", b_flush, 0}
	OUTPUT(""), OUTPUT("unbuffered/"), SIZES("strlen", b_strlen),
	{"fwrite/16", b_fwrite, 16}, {"fwrite/4096", b_fwrite, 4096},
	{"fwrite_unlocked/16", b_fwrite_unlocked, 16}, {"fputs/20", b_fputs, 20},
	{"getc", b_getc, 0}, {"fgetc", b_fgetc, 0}, {"fgets/32", b_fgets, 0}, {"fgets_unlocked/32", b_fgets_unlocked, 0},
	{"fread/16", b_fread, 16}, {"fread/4096", b_fread, 4096}, {"fread_unlocked/16", b_fread_unlocked, 16},
	{"printf/%d", b_printf, 0}, {"snprintf/%d_%s", b_snprintf, 0},
	{"snprintf/%s_%-10s", b_text, 0}, {"snprintf/%08x_%+6d", b_padded, 0}, {"snprintf/%2$s_%1$d", b_places, 0},
	{"snprintf/%g", b_real, 0}, {"snprintf/%.2f", b_fixed, 0}, {"asprintf/%d_%s", b_asprintf, 0}, {"swprintf/%d_%ls_%s", b_swprintf, 0},
	{"sscanf/%d_%d", b_scan_int, 0}, {"sscanf/%s", b_scan_word, 0}, {"sscanf/%lf", b_scan_real, 0}, {"sscanf/%[]", b_scan_set, 0},
	{"swscanf/%d_%ls", b_swscanf, 0}, {"fscanf/%s", b_fscanf, 0}, {"fwscanf/%s", b_fwscanf, 0},
	{"sscanf/exp", b_scan_exp, 0}, {"sscanf/hex", b_scan_hex, 0}, {"sscanf/suppressed", b_scan_suppressed, 0},
	{"fscanf/real", b_fscan_real, 0}, {"fscanf/exp", b_fscan_real, 1},
	{"fscanf/hex", b_fscan_hex, 2}, {"fscanf/suppressed", b_fscan_suppressed, 3},
	{"fwscanf/real", b_fwscan_real, 0}, {"fscanf/unbuffered-real", b_fscan_real, 0},
	{"sscanf/extended", b_scan_extended, 0}, {"fscanf/extended", b_fscan_extended, 4},
	{"sscanf/hex-narrow", b_scan_hex_narrow, 0}, {"fscanf/hex-narrow", b_fscan_real, 2},
	{"sscanf/ring-long", b_scan_ring_long, 0}, {"fscanf/ring-long", b_fscan_real, 5},
	{"strtod/fraction", b_strtod_fraction, 0}, {"strtod/positive", b_strtod_positive, 0},
	{"strtod/long", b_strtod_long, 0}, {"strtod/tiny", b_strtod_tiny, 0},
	{"strtold/fraction", b_strtold_fraction, 0}, {"strtold/long", b_strtold_long, 0},
	{"wcstod/fraction", b_wcstod_fraction, 0},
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
	if (CASES[c].run == b_fscan_real || CASES[c].run == b_fscan_hex ||
	    CASES[c].run == b_fscan_suppressed || CASES[c].run == b_fwscan_real || CASES[c].run == b_fscan_extended) {
		const char *record = numeric[CASES[c].a];
		size_t i = 0, n = strlen(record);
		for (; i + n <= FILE_SIZE; i += n) memcpy(text + i, record, n);
		memset(text + i, ' ', FILE_SIZE - i);
	} else {
		for (size_t i = 0; i < FILE_SIZE; i++) text[i] = i % 32 == 31 ? '\n' : 'a' + i % 26;
	}
	need(!munmap(text, FILE_SIZE));
	memset(data, 'd', sizeof data);
	memset(line, 'l', sizeof line - 1);
	if (atoi(argv[2]) == 2) need(!pthread_create(&t, NULL, sleeper, NULL));
	need((null = fopen("/dev/null", "w")) != NULL && (memory = fdopen(fd, "r")) != NULL && freopen("/dev/null", "w", stdout) != NULL);
	if (!strncmp(argv[1], "unbuffered/", 11)) {
		need(!setvbuf(null, NULL, _IONBF, 0));
		need(!setvbuf(stdout, NULL, _IONBF, 0));
	}
	if (!strcmp(argv[1], "fscanf/unbuffered-real")) need(!setvbuf(memory, NULL, _IONBF, 0));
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
