/* The write calls behind stream output. Runs under strace, whose log is the
   record that is compared. Every stream writes to /dev/null or fails. */
#define _GNU_SOURCE
#include <err.h>
#include <errno.h>
#include <fcntl.h>
#include <float.h>
#include <locale.h>
#include <math.h>
#include <netdb.h>
#include <signal.h>
#include <stdarg.h>
#include <stdio.h>
#include <stdio_ext.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>
#include <wchar.h>

static void mark(const char *s) { write(99, s, strlen(s)); }
static void result(const char *what, long r, int e) { char b[100]; snprintf(b, 100, "%s = %ld errno %d", what, r, e); mark(b); }
#define T(expr) do { errno = 0; long r_ = (expr); result(#expr, r_, errno); } while (0)
static char text[4000];
static const char *cut(int n) { return text + sizeof text - 1 - n; }

static void formats(int (*out)(const char *, ...))
{
	out("a %d b %s c %d\n", 1, "two", 3);
	out(""); out("%s", ""); out("plain"); out("%%"); out("a%%b%%%%c"); out("%5d|%-5d|%05d", 1, 2, 3);
	for (int n = 74; n < 86; n++) {
		out("%s", cut(n)); out("%s%s", cut(n), "xyz"); out("%s%d", cut(n), 12345); out("%s%%%%%d\n", cut(n), 1);
		out("%s%+08.3d|%#010x|%#010o|%#.12o|%p|%030p", cut(n), 5, 0xabc, 0777, 077, (void *)0x1234, (void *)0x99);
		out("%s%05d|%.0d|%.5d", cut(n), 0, 0, 0); out("%s%c%c", cut(n), 'a', 0); out("%s%lc%ls", cut(n), L'z', L"wide");
		out("%s%f|%e|%g|%a", cut(n), 1.5, 123456789012.25, 1e-5, 0.3); out("%s%Lf|%Le|%Lg|%La", cut(n), 1.5L, 123456789012.25L, 1e-5L, 0.3L);
		out("%s%020f|%-20f|%+f|% f", cut(n), -1.5, 2.5, 3.5, 4.5); out("%s%030a|%.20a|%#.0a", cut(n), 1.5, 1.5, 1.0); out("%s%f %F", cut(n), INFINITY, -NAN);
	}
	for (int w = 250; w < 262; w += 3) { out("%*d", w, 1); out("%-*d", w, 1); out("%0*d", w, 1); out("%.*d", w, 1); out("%*s|", w, "s"); }
	out("%600d", 7); out("%1$s %2$d %1$s", "pos", 4); out("%2$0100d%1$s", "pos", 4);
	static const double v[] = {0, -0.0, 1, 9.5, 999999999.5, 1e9, 1e18, 123456789e10, 1.0 / 3, 1e-9, 1e-10, 1.25e-20, DBL_MAX, DBL_MIN, 4.9e-324, 1e100, 100000, 5e-7};
	for (unsigned i = 0; i < sizeof v / sizeof *v; i++) for (int p = 0; p < 60; p = p * 2 + 1 + (p == 15)) {
		out("%s%.*f", cut(70), p, v[i]); out("%s%.*e", cut(75), p, v[i]); out("%s%.*g", cut(72), p, v[i]); out("%s%#.*g", cut(77), p, v[i]); out("%s%.*a", cut(73), p, v[i]);
		out("%s%.*Lf", cut(70), p, (long double)v[i] / 3); out("%s%.*Le", cut(75), p, (long double)v[i] / 3); out("%s%.*Lg", cut(72), p, (long double)v[i]); out("%s%#.*LE", cut(77), p, (long double)v[i]); out("%s%.*La", cut(73), p, (long double)v[i] / 3);
	}
	out("%.300f", 1e-3); out("%.300e", 1e-3); out("%.300Lf", 1e200L); out("%Lf", LDBL_MAX); out("%.4950Lf", LDBL_MIN);
	int n = -1; out("%s%n%s", "ab", &n, "cd"); result("n", n, 0);
}

static FILE *to; static int fd;
static int pr(const char *f, ...) { va_list a; va_start(a, f); errno = 0; int r = vfprintf(to, f, a), e = errno; va_end(a); result("r", r, r < 0 ? e : 0); return r; }
static int pd(const char *f, ...) { va_list a; va_start(a, f); errno = 0; int r = vdprintf(fd, f, a), e = errno; va_end(a); result("r", r, r < 0 ? e : 0); return r; }
static int pw(const wchar_t *f, ...) { va_list a; va_start(a, f); errno = 0; int r = vfwprintf(to, f, a), e = errno; va_end(a); result("r", r, r < 0 ? e : 0); return r; }

static void plain(FILE *f)
{
	T(fputs("line\n", f)); T(fputs("a\nb", f)); T(fputs("", f)); T(putc('x', f)); T(putc('\n', f)); T(fputc('y', f)); T(fwrite("12345678", 2, 4, f)); T(fwrite("", 0, 5, f)); T(fwrite("abc", 3, 0, f));
	T(fputs(cut(30), f)); T(fputs(cut(50), f)); T(fputs("nl\n", f)); T(fflush(f)); T(fflush(f)); T(fputs(cut(1015), f)); T(fputs(cut(20), f)); T(putc('z', f)); T(fputs(cut(1024), f)); T(putc('z', f)); T(fputs(cut(3000), f)); T(fputs("two\nlines\nrest", f)); T(putc('\n', f)); T(fflush(f)); T(ferror(f));
	fprintf(f, "%s", "partial"); T(fseek(f, 0, SEEK_CUR)); fprintf(f, "again"); T(fflush(NULL));
}
static ssize_t cwrite(void *c, const char *b, size_t n) { char t[60]; snprintf(t, 60, "cookie %zu %d", n, b != 0); mark(t); return c && n > 20 ? -1 : (ssize_t)n; }

int main(int argc, char **argv)
{
	memset(text, 't', sizeof text - 1);
	const char *mode = argc > 1 ? argv[1] : "";
	fd = open("/dev/null", O_RDWR); int full = open("/dev/full", O_RDWR), ro = open("/dev/null", O_RDONLY);
	if (!strcmp(mode, "dprintf")) { formats(pd); return 0; }
	if (!strcmp(mode, "stderr")) { dup2(fd, 2); to = stderr; formats(pr); return 0; }
	if (!strcmp(mode, "stdout")) { dup2(fd, 1); to = stdout; formats(pr); return 0; }
	if (!strcmp(mode, "small")) { static char b[48]; to = fdopen(fd, "w"); setvbuf(to, b, _IOFBF, sizeof b); formats(pr); return 0; }
	if (!strcmp(mode, "line")) { to = fdopen(fd, "w"); setvbuf(to, 0, _IOLBF, 0); formats(pr); return 0; }
	mark("errors");
	int bad[] = {-1, 77, full, ro};
	for (int i = 0; i < 4; i++) { fd = bad[i]; pd(""); pd("x"); pd("%s", cut(100)); pd("%s%d%s", cut(100), 5, "more"); pd("%d%s", 5, cut(200)); }
	fd = full; to = fdopen(dup(full), "w"); setvbuf(to, 0, _IONBF, 0); pr(""); pr("x"); pr("%s%d", cut(100), 1); T(ferror(to)); T(fputs("x", to)); T(putc('x', to)); clearerr(to); T(fwrite("", 1, 0, to)); T(ferror(to));
	T(fclose(to));
	int p[2]; pipe2(p, O_NONBLOCK); fcntl(p[1], F_SETPIPE_SZ, 4096); fd = p[1]; pd("%s%d", cut(3000), 1); pd("%s%d", cut(3000), 1); pd("%s", cut(3)); 
	fd = open("/dev/null", O_RDWR);
	for (int k = 0; k < 6; k++) {
		static char b[300]; to = fdopen(dup(fd), k == 5 ? "r+" : "w"); mark("stream");
		if (k == 1) setvbuf(to, 0, _IONBF, 0); if (k == 2) setvbuf(to, 0, _IOLBF, 0); if (k == 3) setvbuf(to, b, _IOFBF, 57); if (k == 4) setvbuf(to, b, _IOLBF, 9);
		plain(to); T(fclose(to));
	}
	dup2(fd, 1); dup2(fd, 2); mark("standard"); plain(stderr); plain(stdout); T(puts("puts")); T(putchar('c')); T(puts("")); fflush(stdout);
	errno = 2; perror("name"); errno = 2; perror(0); errno = 2; perror(""); errno = 3; warn("w %d", 1); warn(0); warnx("x %d", 1); warnx(0); psignal(SIGHUP, "sig"); psignal(SIGHUP, 0); h_errno = 1; herror("host"); herror(0);
	optind = 1; char *av[] = {"prog", "-z", "-a", 0}; mark("getopt"); T(getopt(3, av, "a:")); T(getopt(3, av, "a:"));
	mark("cookie");
	for (int k = 0; k < 6; k++) { static char b[40]; to = fopencookie(k & 1 ? "" : 0, "w", (cookie_io_functions_t){.write = cwrite}); if (k > 3) setvbuf(to, b, _IOFBF, 40); else if (k > 1) setvbuf(to, 0, _IONBF, 0); mark("next"); pr("a%d", 1); pr(""); pr("%s", cut(100)); pr("%s%s", cut(70), cut(30)); T(ferror(to)); T(fflush(to)); T(fclose(to)); }
	mark("wide"); setlocale(LC_ALL, "C.UTF-8");
	for (int k = 0; k < 3; k++) {
		to = fdopen(dup(fd), "w"); if (k == 0) setvbuf(to, 0, _IONBF, 0); if (k == 2) setvbuf(to, 0, _IOLBF, 0); mark("next");
		pw(L""); pw(L"abc\n"); pw(L"\u3042%d%5d|%-5d|%s|%ls|%c|%lc", 1, 2, 3, "nar", L"w\u00e9", 'c', L'\u3042'); pw(L"%10s|%-10ls|%5c", "a", L"b", 'c'); pw(L"%f %.30Lf %#x", 1.5, 2.5L, 255); pw(L"%100d", 1);
		T(fputws(L"wide\nline", to)); T(fputwc(L'\u3042', to)); T(fputwc(L'\n', to)); T(fflush(to)); T(fclose(to));
	}
	mark("memory"); { char m[30]; to = fmemopen(m, 30, "w"); setvbuf(to, 0, _IONBF, 0); pr("%s", cut(20)); pr("%s", cut(20)); T(ftell(to)); T(fclose(to)); char *o; size_t z; to = open_memstream(&o, &z); setvbuf(to, 0, _IONBF, 0); pr("%s%d", cut(100), 5); pr(""); T(fflush(to)); T(z); T(fclose(to)); T(z); }
	mark("exit"); fputs("left over", stdout); fdopen(dup(fd), "w"); to = fdopen(dup(fd), "w"); fputs("unflushed", to);
	return 0;
}
