/* Random sequences of stream operations. Every line shows the result, the
 * flags and the offset of the descriptor below the stream, so buffering is
 * compared as well as contents. Cookie callbacks are logged with their sizes.
 * Every fourth sequence runs in a child on stdin, stdout and stderr and ends
 * with exit. usage: ops FIRST COUNT DIRECTORY */
#define _GNU_SOURCE
#include <errno.h>
#include <fcntl.h>
#include <locale.h>
#include <signal.h>
#include <stdio.h>
#include <stdio_ext.h>
#include <stdlib.h>
#include <string.h>
#include <sys/ioctl.h>
#include <sys/socket.h>
#include <sys/time.h>
#include <sys/wait.h>
#include <unistd.h>
#include <wchar.h>
#include "../pty-output.h"

static unsigned long long state;
static unsigned rnd(unsigned n)
{
	state = state * 6364136223846793005ull + 1442695040888963407ull;
	return (unsigned)(state >> 33) % n;
}
static unsigned length(void)
{
	static const unsigned some[] = {0, 1, 2, 7, 8, 9, 1015, 1016, 1023, 1024, 1025, 1032, 2047, 2048, 2049, 3000, 5000};
	return rnd(3) ? rnd(40) : some[rnd(sizeof some / sizeof *some)];
}
static char out[1 << 20];
static size_t used;
#define SAY(...) do { \
	int count = snprintf(out + used, sizeof out - used, __VA_ARGS__); \
	if (count < 0 || (size_t)count >= sizeof out - used) _exit(99); \
	used += count; \
} while (0)

static const char *hex(const void *p, size_t n)
{
	static const char digits[] = "0123456789abcdef";
	static char text[sizeof out];
	const unsigned char *s = p;
	if (n >= sizeof text / 2) _exit(99);
	for (size_t i = 0; i < n; i++) {
		text[2*i] = digits[s[i] >> 4];
		text[2*i+1] = digits[s[i] & 15];
	}
	text[2*n] = 0;
	return text;
}
static void flush(void)
{
	for (size_t i = 0; i < used;) {
		ssize_t n = write(100, out + i, used - i);
		if (n <= 0) _exit(99);
		i += n;
	}
	used = 0;
}
static void fill(char *p, size_t n)
{
	for (size_t i = 0; i < n; i++) p[i] = rnd(9) ? 'a' + rnd(26) : "\n\n 1,\xc3"[rnd(6)];
}
static void nothing(int s) { }
static size_t least(size_t a, size_t b) { return a < b ? a : b; }

static char data[16384], mine[2][8192], backing[8192];
static wchar_t wide[4096];

/* A cookie over a fixed array whose callbacks also stop short and fail. */
static char store[4096];
static size_t store_at;
static ssize_t outcome(const char *name, size_t n, size_t room)
{
	static const int errors[] = {EIO, EINTR, EAGAIN, ENOSPC};
	size_t part = least(n, room);
	int how = rnd(12);
	ssize_t r = how == 0 ? -1 : how == 1 ? 0 : how < 5 && part ? 1 + rnd(part) : part;
	SAY("  cookie %s %zu = %zd at %zu\n", name, n, r, store_at);
	if (r < 0) errno = errors[rnd(4)];
	return r;
}
static ssize_t cookie_read(void *c, char *p, size_t n)
{
	ssize_t r = outcome("read", n, sizeof store - store_at);
	if (r > 0) memcpy(p, store + store_at, r), store_at += r;
	return r;
}
static ssize_t cookie_write(void *c, const char *p, size_t n)
{
	ssize_t r = outcome("write", n, sizeof store - store_at);
	if (r > 0) memcpy(store + store_at, p, r), store_at += r;
	return r;
}
static int cookie_seek(void *c, off_t *at, int whence)
{
	off_t to = *at + (whence == SEEK_CUR ? store_at : whence == SEEK_END ? sizeof store : 0);
	int bad = to < 0 || to > sizeof store || !rnd(9);
	SAY("  cookie seek %lld %d = %d\n", (long long)*at, whence, bad ? -1 : 0);
	if (bad) return errno = EINVAL, -1;
	*at = store_at = to;
	return 0;
}
static int cookie_close(void *c)
{
	int r = rnd(5) ? 0 : -1;
	SAY("  cookie close = %d\n", r);
	if (r) errno = EIO;
	return r;
}

enum { FILE_KIND, FULL, WRONG, PIPE_IN, PIPE_OUT, SOCKET, INTERRUPTED, COOKIE, MEMORY, GROWING, WIDE, KINDS, STANDARD };

static const char *const modes[] = {"r", "r+", "w", "w+", "a", "a+"};
static char *line;
static size_t room;

static void set_buffer(FILE *f)
{
	static const size_t sizes[] = {0, 1, 7, 8, 9, 10, 16, 64, 1024, 1032, 8192};
	int how = rnd(3);
	size_t n = sizes[rnd(11)];
	char *own = rnd(3) ? mine[rnd(2)] : 0;
	SAY("setvbuf %d %zu %d = %d\n", how, n, !!own, setvbuf(f, own, (int[]){_IOFBF, _IOLBF, _IONBF}[how], n));
}

/* Performs one operation; the result is null once the stream is gone. fd is
 * the regular file below the stream or -1. */
static FILE *step(FILE *f, int kind, int fd, const char *other)
{
	long long r = 0;
	const char *v = "";
	unsigned n = length(), op = rnd(60);
	const char *name = "", *mode = "";
	size_t l = 0;
	char *p;
	errno = 0;
#define OP(text, expression) name = text; r = (expression); break
	switch (op) {
	case 0: case 1: OP("getc", getc(f));
	case 2: case 3: fill(data, 1); OP("putc", putc(data[0], f));
	case 4: case 5: case 6: memset(data, 0, sizeof data); r = fread(data, 1, n, f); v = hex(data, r); name = "fread"; break;
	case 7: case 8: case 9: fill(data, n); OP("fwrite", fwrite(data, 1, n, f));
	case 10: n = n > 2000 ? 9 : n; r = fread(data, 7, n, f); v = hex(data, 7 * r); name = "fread7"; break;
	case 11: fill(data, sizeof data); OP("fwrite5", fwrite(data, 5, n > 1600 ? 3 : n, f));
	case 12: case 13: fill(data, n); data[n] = 0; OP("fputs", fputs(data, f));
	case 14: case 15:
		memset(data, 0xa5, n + 1);
		r = !!fgets(data, n + 1, f);
		if (r) v = hex(data, n + 1);
		name = "fgets";
		break;
	case 16: r = getline(&line, &room, f); if (r > 0) v = hex(line, r); name = "getline"; break;
	case 17: r = getdelim(&line, &room, 'e', f); if (r > 0) v = hex(line, r); name = "getdelim"; break;
	case 18: OP("ungetc", ungetc('A' + rnd(26), f));
	case 19: OP("ungetc eof", ungetc(EOF, f));
	case 20: case 21: OP("fseek set", fseek(f, (long)n - 2, SEEK_SET));
	case 22: OP("fseek cur", fseek(f, (long)rnd(60) - 30, SEEK_CUR));
	case 23: OP("fseek end", fseek(f, -(long)rnd(60), SEEK_END));
	case 24: OP("fseek bad", fseek(f, 0, 7));
	case 25: case 26: OP("ftell", ftell(f));
	case 27: rewind(f); name = "rewind"; break;
	case 28: case 29: OP("fflush", fflush(f));
	case 30: OP("fflush all", fflush(0));
	case 31: clearerr(f); name = "clearerr"; break;
	case 32:
		/* musl calls the null write function of an unbuffered stdin. */
		if (f == stdin && !__fbufsize(f)) { OP("fgetc", fgetc(f)); }
		OP("fprintf", fprintf(f, "%s %d %*c\n", "text", (int)n, rnd(1200), 'x'));
	case 33: {
		char w[61] = {0};
		int d = -1;
		if (rnd(2)) {
			r = fscanf(f, "%60s", w);
			if (r == 1) v = hex(w, sizeof w);
		} else {
			r = fscanf(f, " %*[a-m]%d", &d);
			if (r == 1) v = hex(&d, sizeof d);
		}
		name = "fscanf";
		break;
	}
	case 34: if (rnd(4)) { OP("fileno", fileno(f) == fd); } OP("fputwc", fputwc(rnd(2) ? 0xe9 : 0x3042, f));
	case 35: if (rnd(4)) { fpos_t p; r = fgetpos(f, &p); if (!r) r = fsetpos(f, &p); name = "fpos"; break; } OP("fgetwc", fgetwc(f));
	case 36:
		if (rnd(3)) { __fpurge(f); name = "fpurge"; break; }
		l = 1 + n % 100;
		memset(wide, 0xa5, l * sizeof *wide);
		r = !!fgetws(wide, l, f);
		if (r) v = hex(wide, l * sizeof *wide);
		name = "fgetws";
		break;
	case 37: if (rnd(3) || (fd < 0 && kind != COOKIE)) { OP("fgetc", fgetc(f)); }
		mode = modes[rnd(6)];
		f = freopen(rnd(3) ? other : 0, mode, f);
		name = "freopen";
		r = !!f;
		break;
	case 38: OP("ungetwc", ungetwc((wint_t[]){'a', 0xe9, 0x3042, 0x1f600, WEOF}[rnd(5)], f));
	case 39: for (l = 0; l < n % 2100; l++) wide[l] = rnd(9) ? 'a' + rnd(26) : L"\n 1\xe9\x3042"[rnd(5)];
		wide[l] = 0;
		OP("fputws", fputws(wide, f));
	case 40: OP("fwprintf", fwprintf(f, L"%ls %d %*c\n", L"\x3042 text", (int)n, rnd(1200), 'x'));
	case 41:
		/* musl pushes an ASCII character back by moving the pointer only.
		 * The byte before it is then whatever the heap held if the character
		 * never was in the buffer: without a buffer and with fmemopen. */
		if (!__fbufsize(f) || kind == MEMORY) { OP("getwc", getwc(f)); }
		if (rnd(2)) {
			wchar_t w[61];
			memset(w, 0xa5, sizeof w);
			r = fwscanf(f, L"%60ls", w);
			if (r == 1) v = hex(w, sizeof w);
		} else {
			int d = -1;
			r = fwscanf(f, L" %*[a-m]%d", &d);
			if (r == 1) v = hex(&d, sizeof d);
		}
		name = "fwscanf";
		break;
	case 42: OP("getw", getw(f));
	case 43: OP("putw", putw(n, f));
	case 44: case 45:
		/* With data in the old buffer a change of buffers is undefined. */
		name = "fflush set";
		if ((r = fflush(f)) || !rnd(4)) break;
		if (rnd(2)) { set_buffer(f); break; }
		switch (rnd(3)) {
		case 0: setbuf(f, rnd(2) ? mine[1] : 0); name = "setbuf"; break;
		case 1: setbuffer(f, rnd(2) ? mine[1] : 0, n); name = "setbuffer"; break;
		case 2: setlinebuf(f); name = "setlinebuf"; break;
		}
		break;
	case 46: case 47: p = fgetln(f, &l); r = p ? l : -1; if (p) v = hex(p, l); name = "fgetln"; break;
	case 48: OP("fsetlocking", __fsetlocking(f, (int[]){FSETLOCKING_QUERY, FSETLOCKING_INTERNAL, FSETLOCKING_BYCALLER}[rnd(3)]));
	case 49: if (rnd(3)) { OP("ftello", ftello(f)); } __fseterr(f); name = "fseterr"; break;
	case 50: case 51:
		p = (char *)__freadptr(f, &l);
		if (p) { r = l; v = hex(p, l); __freadptrinc(f, rnd(2) ? l : l / 2); }
		else v = "null";
		name = "freadptr";
		break;
	case 52: OP("getc_unlocked", rnd(2) ? getc_unlocked(f) : fgetc_unlocked(f));
	case 53: OP("putc_unlocked", rnd(2) ? putc_unlocked('\n', f) : fputc_unlocked('u', f));
	case 54: fill(data, n); data[n] = 0; OP("fputs_unlocked", rnd(2) ? fputs_unlocked(data, f) : fwrite_unlocked(data, 3, n / 3, f));
	case 55:
		if (rnd(2)) {
			memset(data, 0xa5, n + 1);
			r = !!fgets_unlocked(data, n + 1, f);
			if (r) v = hex(data, n + 1);
		} else r = fread_unlocked(data, 1, n, f), v = hex(data, r);
		name = "fgets_unlocked";
		break;
	case 56: r = fflush_unlocked(f); if (!rnd(3)) clearerr_unlocked(f); name = "fflush_unlocked"; break;
	case 57: { int c = -1, d = -1, e = -1; char w[64] = ""; double x = 0;
		switch (rnd(6)) {
		case 0: r = fscanf(f, "%5c%n", w, &c); break;
		case 1: r = fscanf(f, "%i,%i%n", &c, &d, &e); break;
		case 2: r = fscanf(f, "%60[^\n]\n", w); break;
		case 3: r = fscanf(f, "%lf%n", &x, &c); break;
		case 4: r = fscanf(f, "%3s%3s%n", w, w + 8, &c); break;
		case 5: r = fscanf(f, "a%n%*[b-z]%n %1d", &c, &d, &e); break;
		}
		int saved = errno;
		SAY("  scan %d %d %d %s\n", c, d, e, hex(&x, sizeof x));
		errno = saved;
		v = hex(w, sizeof w);
		name = "fscanf more";
		break;
	}
	case 58: { char w[64] = ""; flockfile(f); r = ftrylockfile(f); if (!r) funlockfile(f); r = r * 8 + getc_unlocked(f); funlockfile(f); name = "flockfile"; break; }
	case 59: if (rnd(2)) { OP("fwide", fwide(f, (int)rnd(3) - 1)); } OP("fgetc", fgetc(f));
	}
	int e = errno;
	if (!f) { SAY("%s %s null %d\n", name, mode, e); return 0; }
	SAY("%s %u = %lld %s errno %d eof %d err %d at %lld", name, n, r, v, r <= 0 ? e : 0, !!feof(f), !!ferror(f),
	    fd >= 0 ? (long long)lseek(fd, 0, SEEK_CUR) : 0);
	SAY(" pending %zu ahead %zu reading %d writing %d wide %d size %zu line %d can %d%d\n", __fpending(f), __freadahead(f),
	    !!__freading(f), !!__fwriting(f), fwide(f, 0), __fbufsize(f), !!__flbf(f), !!__freadable(f), !!__fwritable(f));
	return f;
}

static size_t read_all(int fd, char *buf, size_t cap)
{
	size_t got = 0;
	for (;;) {
		char extra;
		ssize_t n = got == cap ? read(fd, &extra, 1) : read(fd, buf + got, cap - got);
		if (n < 0 && errno == EINTR) continue;
		if (n < 0 || (n && got == cap)) _exit(98);
		if (!n) return got;
		got += n;
	}
}

static void sequence(unsigned seed, const char *dir)
{
	char path[300], other[300], *bytes = 0, *area = 0;
	wchar_t *words = 0;
	size_t bytes_size = 0, words_size = 0, extent = 0;
	int kind = rnd(3) ? rnd(2) ? FILE_KIND : COOKIE + rnd(4) : rnd(KINDS), pair[2] = {-1, -1};
	const char *mode = modes[rnd(6)];
	snprintf(path, sizeof path, "%s/data", dir);
	snprintf(other, sizeof other, "%s/other", dir);
	FILE *f = 0;
	line = 0;
	room = 0;

	for (int i = 0; i < 2; i++) {
		int fd = open(i ? other : path, O_WRONLY | O_CREAT | O_TRUNC, 0600);
		size_t n = length() + length();
		fill(data, n);
		write(fd, data, n);
		close(fd);
	}
	errno = 0;
	switch (kind) {
	case FILE_KIND: f = fopen(path, mode); break;
	case FULL: f = fopen("/dev/full", mode = "w"); break;
	case WRONG: f = fdopen(open(path, rnd(2) ? O_RDONLY : O_WRONLY), mode = rnd(2) ? "r+" : "w"); break;
	case PIPE_IN: {
		pipe2(pair, O_NONBLOCK);
		size_t n = length();
		fill(data, n);
		write(pair[1], data, n);
		if (rnd(2)) close(pair[1]), pair[1] = -1;
		f = fdopen(pair[0], mode = "r");
		break;
	}
	case PIPE_OUT:
		pipe2(pair, O_NONBLOCK);
		fcntl(pair[1], F_SETPIPE_SZ, 4096);
		f = fdopen(pair[1], mode = "w");
		if (!rnd(3)) close(pair[0]), pair[0] = -1;
		break;
	case SOCKET:
		socketpair(AF_UNIX, SOCK_STREAM | SOCK_NONBLOCK, 0, pair);
		f = fdopen(pair[0], mode = "r+");
		write(pair[1], "one\ntwo", 7);
		break;
	case INTERRUPTED: {
		/* Nothing to read: every read waits until the timer goes off. */
		struct itimerval t = {{0, 2000}, {0, 2000}};
		struct sigaction sa = {.sa_handler = nothing};
		pipe(pair);
		sigaction(SIGALRM, &sa, 0);
		setitimer(ITIMER_REAL, &t, 0);
		int r = rnd(2);
		if (!r) {
			static char zero[65536];
			fcntl(pair[1], F_SETFL, O_NONBLOCK);
			while (write(pair[1], zero, sizeof zero) > 0);
			fcntl(pair[1], F_SETFL, 0);
		}
		f = fdopen(pair[!r], mode = r ? "r" : "w");
		break;
	}
	case COOKIE:
		fill(store, sizeof store);
		store_at = 0;
		f = fopencookie(0, mode, (cookie_io_functions_t){rnd(9) ? cookie_read : 0, rnd(9) ? cookie_write : 0,
		                rnd(5) ? cookie_seek : 0, rnd(5) ? cookie_close : 0});
		break;
	case MEMORY:
		/* Not size zero: musl then stores a byte outside of the object. */
		extent = 1 + length();
		area = rnd(4) ? backing : 0;
		if (area) {
			fill(area, extent);
			if (rnd(2)) area[rnd(extent)] = 0;
		}
		f = fmemopen(area, extent, mode);
		break;
	case GROWING: f = open_memstream(&bytes, &bytes_size); mode = "w"; break;
	case WIDE: f = open_wmemstream(&words, &words_size); mode = "w"; break;
	}
	SAY("== %u kind %d mode %s %s\n", seed, kind, mode, f ? "open" : "null");
	if (!f) return;
	int fd = kind >= COOKIE && kind <= WIDE ? -1 : fileno(f), steps = kind == INTERRUPTED ? 4 : 3 + rnd(25);
	int regular = kind == FILE_KIND || kind == WRONG;
	if (!rnd(3)) set_buffer(f);
	for (int k = 0; f && k < steps; k++) {
		f = step(f, kind, regular ? fd : -1, other);
		if (f && kind == GROWING) SAY("  memory %zu\n", bytes_size);
		if (f && kind == WIDE) SAY("  memory %zu\n", words_size);
	}
	if (f) {
		errno = 0;
		int r = fclose(f);
		SAY("fclose = %d errno %d\n", r, r ? errno : 0);
	}
	if (kind == COOKIE) SAY("store %zu %s\n", store_at, hex(store, sizeof store));
	if (area) SAY("area %s\n", hex(area, extent));
	if (bytes) SAY("bytes %zu %s end %d\n", bytes_size, hex(bytes, bytes_size), bytes[bytes_size]);
	if (words) SAY("words %zu %s end %d\n", words_size, hex(words, sizeof *words * words_size), (int)words[words_size]);
	free(bytes);
	free(words);
	if (kind == INTERRUPTED) {
		struct itimerval none = {{0}};
		setitimer(ITIMER_REAL, &none, 0);
	}
	for (int i = 0; i < 2; i++) if (pair[i] >= 0 && pair[i] != fd) {
		/* Only the socket has a readable second end. Closing its peer
		 * with unread input can reset the connection after the last byte. */
		if (fcntl(pair[i], F_SETFL, O_NONBLOCK) < 0) _exit(98);
		while (!i || kind == SOCKET) {
			ssize_t n = read(pair[i], data, sizeof data);
			if (n < 0 && errno == EINTR) continue;
			if (n < 0 && kind == SOCKET && errno == ECONNRESET) {
				SAY("other end reset\n");
				break;
			}
			if (n < 0) _exit(98);
			if (!n) break;
			if (kind != INTERRUPTED) SAY("other end %zd %s\n", n, hex(data, n));
		}
		close(pair[i]);
	}
	for (int i = 0; i < 2; i++) {
		int g = open(i ? other : path, O_RDONLY);
		static char all[1 << 17];
		size_t n = read_all(g, all, sizeof all);
		SAY("contents %zu %s\n", n, hex(all, n));
		close(g);
	}
	free(line);
}

/* Input is a file or a pipe; output is a file, a pipe or a terminal. */
static void standard(unsigned seed, const char *dir)
{
	char path[3][300];
	int fd[3], pair[2] = {-1, -1}, in[2] = {-1, -1}, output = rnd(3), input = rnd(2), status = 0;
	for (int i = 0; i < 3; i++) {
		snprintf(path[i], sizeof *path, "%s/std%d", dir, i);
		fd[i] = open(path[i], O_RDWR | O_CREAT | O_TRUNC, 0600);
	}
	size_t n = length();
	fill(data, n);
	write(fd[0], data, n);
	lseek(fd[0], least(n, rnd(9)), SEEK_SET);
	if (input) {
		pipe(in);
		write(in[1], data, n);
		close(in[1]);
	}
	if (output == 1) pipe(pair);
	if (output == 2) {
		pair[0] = posix_openpt(O_RDWR | O_NOCTTY);
		grantpt(pair[0]);
		unlockpt(pair[0]);
		pair[1] = open(ptsname(pair[0]), O_RDWR | O_NOCTTY);
	}
	SAY("== %u kind %d input %d output %d\n", seed, STANDARD, input, output);
	flush();
	int end = rnd(5);
	pid_t child = fork();
	if (child < 0) _exit(98);
	if (!child) {
		FILE *streams[4] = {stdin, stdout, stderr, 0};
		int below[4] = {input ? -1 : 0, output ? -1 : 1, 2, -1};
		if (signal(SIGALRM, SIG_DFL) == SIG_ERR) _exit(98);
		alarm(5);
		dup2(input ? in[0] : fd[0], 0);
		dup2(output ? pair[1] : fd[1], 1);
		dup2(fd[2], 2);
		for (int i = 3; i < 100; i++) close(i);
		if (!rnd(3)) streams[3] = fopen(path[2], "a+"), below[3] = fileno(streams[3]);
		if (!rnd(4)) set_buffer(streams[rnd(3)]);
		line = 0;
		for (int k = 3 + rnd(12); k; k--) {
			int w = (int[]){0, 0, 1, 1, 1, 2, 3}[rnd(7)], waiting = 0;
			if (!streams[w]) continue;
			switch (rnd(9)) {
			case 0: SAY("puts %d\n", puts("line")); break;
			case 1: SAY("printf %d\n", printf("%s-%d", "part", rnd(99))); break;
			case 2: SAY("putchar %d\n", rnd(2) ? putchar('\n') : putchar_unlocked('c')); break;
			case 3: SAY("getchar %d\n", rnd(2) ? getchar() : getchar_unlocked()); break;
			case 4: errno = ENOENT; perror(rnd(2) ? "name" : 0); break;
			case 5: SAY("wide %d\n", rnd(2) ? (int)putwchar(0x3042) : (int)getwchar()); break;
			case 6: if (!rnd(3)) { SAY("fclose %d = %d\n", w, fclose(streams[w])); streams[w] = 0; break; }
			default: SAY("%d ", w); streams[w] = step(streams[w], STANDARD, below[w], path[2]); break;
			}
			/* Standard names stay usable only while their stream is open. */
			if (!streams[0] || !streams[1] || !streams[2]) k = 1;
			if (output == 1) { ioctl(1, FIONREAD, &waiting); SAY("  in the pipe %d\n", waiting); }
			SAY("  offsets %lld %lld\n", (long long)lseek(0, 0, SEEK_CUR), output ? 0ll : (long long)lseek(1, 0, SEEK_CUR));
		}
		flush();
		if (!end) _exit(3);
		exit(end);
	}
	if (input) close(in[0]);
	if (output) {
		static char all[1 << 17];
		size_t got = 0;
		if (output == 2) {
			got = pty_output(pair[0], pair[1], child, &status, all, sizeof all);
			close(pair[1]);
		} else {
			close(pair[1]);
			if (waitpid(child, &status, 0) != child) _exit(98);
			got = read_all(pair[0], all, sizeof all);
		}
		close(pair[0]);
		SAY("output %zu %s\n", got, hex(all, got));
	} else if (waitpid(child, &status, 0) != child) _exit(98);
	if (!WIFEXITED(status) || WEXITSTATUS(status) != (end ? end : 3)) _exit(98);
	SAY("status %x\n", status);
	for (int i = 0; i < 3; i++) {
		static char all[1 << 17];
		off_t at = lseek(fd[i], 0, SEEK_CUR);
		if (at < 0 || lseek(fd[i], 0, SEEK_SET) != 0) _exit(98);
		size_t r = read_all(fd[i], all, sizeof all);
		SAY("std%d at %lld contents %zu %s\n", i, (long long)at, r, hex(all, r));
		close(fd[i]);
	}
}

int main(int argc, char **argv)
{
	unsigned first = atoi(argv[1]), count = atoi(argv[2]);
	dup2(1, 100);
	signal(SIGPIPE, SIG_IGN);
	setlocale(LC_ALL, "C.UTF-8");
	for (unsigned i = first; i < first + count; i++) {
		state = i * 0x9e3779b97f4a7c15ull + 1;
		rnd(2);
		if (i % 4 == 3) standard(i, argv[3]);
		else sequence(i, argv[3]);
		SAY("done %u\n", i);
		flush();
	}
	return 0;
}
