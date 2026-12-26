/* Random operations on every kind of stream. Each record is a hash of all
   results, errors, positions and buffer states of one sequence. The last part
   closes a pipe while another thread opens a stream. */
#include "gaps.h"
#include <limits.h>
#include <locale.h>
#include <pthread.h>
#include <stdio_ext.h>
#include <sys/mman.h>
#include <wchar.h>

static uint64_t h;
static int trace;
static uint32_t seed;
static unsigned next(unsigned n)
{
	seed = seed * 1103515245 + 12345;
	return (seed >> 16) % n;
}
static void add(const void *p, size_t n)
{
	for (size_t i = 0; i < n; i++) h = (h ^ ((const unsigned char *)p)[i]) * 1099511628211u;
}
static void note(const char *what, long long r)
{
	int e = errno;
	add(&r, sizeof r), add(&e, sizeof e);
	if (trace) printf("  %s = %lld errno %d\n", what, r, e);
	errno = 0;
}

/* A program's stream over an array, which gives short counts and errors. */
struct store { char data[9000]; size_t at, size; unsigned mood; };
static ssize_t get(void *c, char *p, size_t n)
{
	struct store *s = c;
	unsigned way = s->mood++ % 13;
	if (way == 7) { errno = EIO; return -1; }
	if (way == 9) return 0;
	if (way % 3 == 1 && n > 5) n = 5;
	if (n > s->size - s->at) n = s->size - s->at;
	memcpy(p, s->data + s->at, n);
	s->at += n;
	note("get", n);
	return n;
}
static ssize_t set(void *c, const char *p, size_t n)
{
	struct store *s = c;
	unsigned way = s->mood++ % 11;
	if (way == 5) { errno = ENOSPC; return -1; }
	if (way == 8 && n > 3) n = 3;
	if (n > sizeof s->data - s->at) n = sizeof s->data - s->at;
	memcpy(s->data + s->at, p, n);
	s->at += n;
	if (s->at > s->size) s->size = s->at;
	note("set", n);
	return n;
}
static int move(void *c, off_t *off, int whence)
{
	struct store *s = c;
	off_t to = *off + (whence == 1 ? s->at : whence == 2 ? s->size : 0);
	if (to < 0 || to > (off_t)s->size) { errno = EDOM; return -1; }
	*off = s->at = to;
	return 0;
}
static int shut(void *c) { errno = EDOM; return 3; }

static const char *const modes[] = {"r", "w", "a", "r+", "w+", "a+"};
static char content[8000];
static char place[4000];
static struct store store;
static char *grown;
static wchar_t *wide;
static size_t grown_size;
static char own[600];

static FILE *start(int kind, const char *mode)
{
	cookie_io_functions_t io = {get, set, move, shut};
	switch (kind) {
	case 0: {
		int fd = memfd_create("x", 0);
		write(fd, content, sizeof content);
		lseek(fd, 0, SEEK_SET);
		if (*mode == 'w') ftruncate(fd, 0);
		return fdopen(fd, mode);
	}
	case 1:
		memcpy(place, content, sizeof place);
		place[next(sizeof place)] = 0;
		return fmemopen(place, 1 + next(sizeof place), mode);
	case 2: return fmemopen(0, 1 + next(3000), mode);
	case 3: return open_memstream(&grown, &grown_size);
	case 4: return open_wmemstream(&wide, &grown_size);
	case 5: case 6:
		memcpy(store.data, content, sizeof content);
		store.size = sizeof content;
		store.at = 0;
		store.mood = next(143);
		if (kind == 6) io.seek = 0, io.close = 0;
		return fopencookie(&store, mode, io);
	default: return fdopen(open("/dev/full", O_WRONLY), mode);
	}
}
static void state(FILE *f)
{
	size_t n = 0;
	const char *p = __freadptr(f, &n);
	long long v[] = {feof(f), ferror(f), __freading(f), __fwriting(f), __fpending(f), __freadahead(f), n, __fbufsize(f), __flbf(f)};
	if (p) add(p, n);
	add(v, sizeof v);
	if (trace) printf("  eof %lld err %lld r %lld w %lld pend %lld ahead %lld\n", v[0], v[1], v[2], v[3], v[4], v[5]);
}
static void sequence(int kind, int number, int letters)
{
	static char buf[9000], *line;
	static wchar_t text[300];
	static size_t size;
	const char *mode = modes[number % 6];
	h = 14695981039346656037u;
	seed = number * 977 + kind * 31 + letters;
	errno = 0;
	FILE *f = start(kind, mode);
	if (!f) { printf("%d %d no stream %d\n", kind, number, errno); return; }
	switch (next(6)) {
	case 0: note("setvbuf", setvbuf(f, 0, _IONBF, 0)); break;
	case 1: note("setvbuf", setvbuf(f, own, _IOFBF, next(40))); break;
	case 2: note("setvbuf", setvbuf(f, own, _IOLBF, 9 + next(500))); break;
	case 3: note("setvbuf", setvbuf(f, 0, _IOLBF, 77)); break;
	}
	errno = 0;
	for (int i = 0; i < 60; i++) {
		size_t n = next(4) ? next(40) : next(2500), k = 1 + next(3);
		if (!letters || kind == 3) {
			switch (next(17)) {
			case 0: note("fgetc", fgetc(f)); break;
			case 1: note("fputc", fputc(next(5) ? 'a' + n % 26 : '\n', f)); break;
			case 2: {
				size_t r = fread(buf, k, n, f);
				add(buf, r * k);
				note("fread", r);
				break;
			}
			case 3: note("fwrite", fwrite(content + next(100), k, n, f)); break;
			case 4: {
				char *r = fgets(buf, 1 + n, f);
				if (r) add(buf, strlen(buf));
				note("fgets", !!r);
				break;
			}
			case 5: note("fputs", fputs("some text\nand more", f)); break;
			case 6: {
				ssize_t r = getdelim(&line, &size, next(2) ? '\n' : 'k', f);
				if (r > 0) add(line, r + 1);
				note("getdelim", r);
				break;
			}
			case 7: note("ungetc", ungetc(next(9) ? 'U' : EOF, f)); break;
			case 8: note("fseek", fseek(f, (long)n - 900, next(4))); break;
			case 9: note("fseek", fseek(f, next(700), SEEK_SET)); break;
			case 10: note("ftell", ftell(f)); break;
			case 11: note("fflush", fflush(f)); break;
			case 12: rewind(f); note("rewind", 0); break;
			case 13: clearerr(f); note("clearerr", 0); break;
			case 14: note("fprintf", fprintf(f, "%*d\n%s", (int)n, 42, "z")); break;
			case 15: {
				int a = -5;
				buf[0] = 0;
				note("fscanf", fscanf(f, "%d%30[a-z\n]", &a, buf));
				add(&a, sizeof a), add(buf, strlen(buf));
				break;
			}
			case 16: {
				size_t len = 0;
				char *r = fgetln(f, &len);
				if (r) add(r, len);
				note("fgetln", len);
			}
			}
		} else {
			static const wint_t some[] = {'a', '\n', 0xe9, 0x20ac, 0x1f600, 0xd800, 0x110000, WEOF, 0, 0xdf80};
			switch (next(11)) {
			case 0: case 1: note("fgetwc", fgetwc(f)); break;
			case 2: note("fputwc", fputwc(some[next(10)], f)); break;
			case 3: note("ungetwc", ungetwc(some[next(10)], f)); break;
			case 4: {
				wchar_t *r = fgetws(text, 1 + n % 299, f);
				if (r) add(text, wcslen(text) * 4);
				note("fgetws", !!r);
				break;
			}
			case 5: {
				size_t m = n % 299;
				for (size_t j = 0; j < m; j++) text[j] = next(60) ? some[next(4)] : some[next(5)];
				if (m && !next(3)) text[m - 1] = 0xd900;
				text[m] = 0;
				note("fputws", fputws(text, f));
				break;
			}
			case 6: note("fseek", fseek(f, next(700), SEEK_SET)); break;
			case 7: note("fflush", fflush(f)); break;
			case 8: note("fwide", fwide(f, (int)next(3) - 1)); break;
			case 9: {
				int r = fwprintf(f, L"%*d\u20ac%ls", (int)(n % 90), 42, L"\u00e9");
				if (r < 0) errno = 0; /* musl reports EOVERFLOW after a failed write */
				note("fwprintf", r);
				break;
			}
			case 10: {
				/* musl returns a character without storing it. Without a buffer and
				   after a refill of fmemopen it is not there. */
				if (!__fbufsize(f) || kind == 1 || kind == 2) break;
				int a = -5;
				text[0] = 0;
				note("fwscanf", fwscanf(f, L"%d%30l[^\n]", &a, text));
				add(&a, sizeof a), add(text, wcslen(text) * 4);
			}
			}
		}
		state(f);
		if (kind == 3) add(grown, grown_size), add(&grown_size, sizeof grown_size);
		if (kind == 4) add(wide, grown_size * 4), add(&grown_size, sizeof grown_size);
	}
	if (kind == 0) {
		int copy = dup(fileno(f));
		note("fclose", fclose(f));
		lseek(copy, 0, SEEK_SET);
		ssize_t r = read(copy, buf, sizeof buf);
		add(buf, r > 0 ? r : 0);
		note("read", r);
		close(copy);
	} else note("fclose", fclose(f));
	if (kind == 1) add(place, sizeof place);
	if (kind == 5 || kind == 6) add(store.data, store.size);
	if (kind == 3) free(grown);
	if (kind == 4) free(wide);
	printf("%d %d %d %s %016llx\n", kind, number, letters, mode, (unsigned long long)h);
}

static FILE *pipe_stream;
static void *close_it(void *p) { return (void *)(long)pclose(pipe_stream); }
/* The rest of the output waits for the thread that opens the other end. */
static void full_pipe(void)
{
	char path[] = "/tmp/gapXXXXXX", command[64];
	static char block[65536];
	close(mkstemp(path));
	unlink(path);
	mkfifo(path, 0600);
	snprintf(command, sizeof command, "exec cat > %s", path);
	pipe_stream = popen(command, "w");
	fcntl(fileno(pipe_stream), F_SETPIPE_SZ, 65536);
	write(fileno(pipe_stream), block, sizeof block);
	fputs("rest", pipe_stream);
	pthread_t t;
	pthread_create(&t, 0, close_it, 0);
	usleep(200000);
	alarm(5);
	FILE *f = fopen("/dev/null", "r");
	fclose(f);
	f = fopen(path, "r");
	size_t n = 0, r;
	while ((r = fread(block, 1, sizeof block, f))) n += r;
	fclose(f);
	void *status;
	pthread_join(t, &status);
	alarm(0);
	printf("pclose %ld with %zu bytes\n", (long)status, n);
	unlink(path);
}

int main(int argc, char **argv)
{
	setlocale(LC_ALL, "C.UTF-8");
	for (size_t i = 0; i < sizeof content; i++)
		content[i] = i % 37 == 5 ? '\n' : i % 101 == 50 ? '4' : i % 67 == 9 ? "\xc3\xa9\xe2\x82\xac\xff"[i % 6] : 'a' + i * 7 % 26;
	content[1700] = 0;
	if (argc > 3) {
		trace = 1;
		sequence(atoi(argv[1]), atoi(argv[2]), atoi(argv[3]));
		return 0;
	}
	for (int letters = 0; letters < 2; letters++)
		for (int kind = 0; kind < 8; kind++)
			for (int number = 0; number < 60; number++) sequence(kind, number, letters);
	fflush(stdout);
	full_pipe();
	return 0;
}
