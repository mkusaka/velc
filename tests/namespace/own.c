/* A program of ISO C11 that refers to every function of it (functions.h) and
 * calls most of them. own.py links it with a function of its own whose name C
 * does not reserve: the library must not call that, and there must not be two. */
#include <assert.h>
#include <complex.h>
#include <ctype.h>
#include <errno.h>
#include <fenv.h>
#include <inttypes.h>
#include <locale.h>
#include <math.h>
#include <setjmp.h>
#include <signal.h>
#include <stdarg.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <threads.h>
#include <time.h>
#include <uchar.h>
#include <wchar.h>
#include <wctype.h>

#define F(name) extern char name##_address[] __asm__(#name);
#include "functions.h"
#undef F
#define F(name) name##_address,
char *volatile functions[] = {
#include "functions.h"
};

#define NEED(x) do { if (!(x)) { fprintf(stderr, "line %d: %s\n", __LINE__, #x); _Exit(1); } } while (0)
static tss_t key;
static mtx_t mutex;
static cnd_t condition;
static once_flag once = ONCE_FLAG_INIT;
static int ready, ended;
static void count(void) { ended++; }
static void quit(void) { ended++; }
static void gone(void *p) { ended += *(int *)p; }
static void caught(int s) { signal(s, SIG_DFL); }
static int compare(const void *a, const void *b) { return *(const int *)a - *(const int *)b; }

static int thread(void *p)
{
	static int one = 1;
	call_once(&once, count);
	NEED(!tss_set(key, &one) && tss_get(key) == &one);
	NEED(!mtx_lock(&mutex));
	ready = 1;
	cnd_signal(&condition);
	cnd_broadcast(&condition);
	mtx_unlock(&mutex);
	thrd_yield();
	if (p) thrd_exit(7);
	return 7;
}

static int idle(void *p) { (void)p; return 0; }

static void threads(void)
{
	struct timespec t;
	thrd_t a;
	int r = 0;
	NEED(!mtx_init(&mutex, mtx_timed | mtx_recursive) && !cnd_init(&condition) && !tss_create(&key, gone));
	for (int i = 0; i < 2; i++) {
		ready = 0;
		NEED(!mtx_lock(&mutex) && !mtx_trylock(&mutex) && !mtx_unlock(&mutex));
		NEED(!thrd_create(&a, thread, i ? &r : 0));
		timespec_get(&t, TIME_UTC);
		t.tv_sec += 20;
		while (!ready) NEED(!(i ? cnd_wait(&condition, &mutex) : cnd_timedwait(&condition, &mutex, &t)));
		NEED(!mtx_unlock(&mutex) && !mtx_timedlock(&mutex, &t) && !mtx_unlock(&mutex));
		NEED(!thrd_join(a, &r) && r == 7);
	}
	NEED(!thrd_create(&a, idle, 0) && !thrd_detach(a) && thrd_equal(thrd_current(), thrd_current()));
	t = (struct timespec){0, 1000000};
	thrd_sleep(&t, 0);
	tss_delete(key);
	cnd_destroy(&condition);
}

static void print(FILE *f, const char *form, ...)
{
	va_list ap;
	va_start(ap, form);
	vfprintf(f, form, ap);
	va_end(ap);
}

static void streams(void)
{
	char line[200], name[L_tmpnam], other[L_tmpnam + 2];
	wchar_t wide[100];
	int n = 0;
	double d;
	long double l;
	fpos_t at;
	FILE *f = tmpfile();
	NEED(f && !setvbuf(f, 0, _IOLBF, 100));
	print(f, "%d %s %g %La %ls %lc %p\n", 5, "text", 1.5, 2.5L, L"wide", (wint_t)L'c', (void *)f);
	rewind(f);
	NEED(!fgetpos(f, &at) && fgets(line, sizeof line, f) && !fsetpos(f, &at));
	NEED(fscanf(f, "%d %199s %lf %Lf", &n, line, &d, &l) == 4 && n == 5 && d == 1.5 && l == 2.5L);
	NEED(!fseek(f, 0, SEEK_END) && ftell(f) > 0 && fputc('x', f) == 'x' && putc('y', f) == 'y' && fputs("z", f) >= 0);
	NEED(fwrite("ab", 1, 2, f) == 2 && !fflush(f) && !fflush(0) && !ferror(f));
	rewind(f);
	NEED(fgetc(f) == '5' && ungetc('6', f) == '6' && getc(f) == '6' && fread(line, 1, 3, f) == 3 && !feof(f));
	clearerr(f);
	NEED(!fclose(f) && tmpnam(name));
	NEED((f = fopen(name, "w+x")) && fwide(f, 1) > 0 && fputws(L"9 w\n", f) >= 0 && fputwc(L'q', f) == L'q');
	NEED(fwprintf(f, L"%d %ls %s %g\n", 4, L"w", "n", 2.5) > 0);
	rewind(f);
	NEED(fgetwc(f) == L'9' && ungetwc(L'8', f) == L'8' && fwscanf(f, L"%d %99ls", &n, wide) == 2 && n == 8);
	NEED(fgetws(wide, 100, f) && !fclose(f));
	strcat(strcpy(other, name), "x");
	NEED(!rename(name, other) && (f = fopen(other, "r")) && (f = freopen(other, "a", f)) && !fclose(f) && !remove(other));
	NEED(!fopen(name, "r") && errno == ENOENT);
	perror("expected");
	NEED(snprintf(line, sizeof line, "%-8.3f|%+e|%#x|%n", 1.25, 1e300, 255, &n) == n && sprintf(line, "%s", "s") == 1);
	NEED(sscanf("0x1p3 abc", "%lf %[a-c]", &d, line) == 2 && d == 8);
	NEED(swprintf(wide, 100, L"%d %s", 3, "x") == 3 && swscanf(L"17", L"%d", &n) == 1 && n == 17);
	NEED(printf("%s", "") == 0 && puts("out") >= 0 && putchar('\n') == '\n' && scanf("%d", &n) == EOF && getchar() == EOF);
}

static void words(void)
{
	char s[100] = "b,a", *p;
	wchar_t w[100];
	mbstate_t state = {0};
	char16_t c16;
	char32_t c32;
	const char *from = "text";
	const wchar_t *wfrom = L"text";
	int numbers[] = {3, 1, 2}, one = 1;
	NEED(setlocale(LC_ALL, "") && setlocale(LC_ALL, "C.UTF-8") && localeconv());
	NEED(strtok(s, ",") && strerror(EINVAL) && strcoll("a", "b") < 0 && strxfrm(s, "abc", 100) == 3 && strstr("abcd", "cd") && strpbrk("abc", "c"));
	NEED(mbstowcs(w, "h\xc3\xa9", 100) == 2 && wcstombs(s, w, 100) == 3 && mbtowc(w, "a", 1) == 1 && mblen("a", 1) == 1 && wctomb(s, L'a') == 1);
	NEED(mbrtowc(w, "a", 1, 0) == 1 && mbrlen("a", 1, 0) == 1 && wcrtomb(s, L'a', 0) == 1 && mbrtoc16(&c16, "a", 1, 0) == 1 && mbrtoc32(&c32, "a", 1, 0) == 1);
	NEED(c16rtomb(s, u'a', 0) == 1 && c32rtomb(s, U'a', 0) == 1 && mbsrtowcs(w, &from, 100, &state) == 4 && wcsrtombs(s, &wfrom, 100, &state) == 4);
	NEED(btowc('a') == L'a' && wctob(L'a') == 'a' && iswalpha(L'a') && towupper(L'a') == L'A' && iswctype(L'a', wctype("alpha")) && towctrans(L'a', wctrans("toupper")) == L'A');
	NEED(isalpha('a') && toupper('a') == 'A' && wcscoll(L"a", L"b") < 0 && wcsxfrm(w, L"abc", 100) == 3 && wcsstr(L"abc", L"bc"));
	NEED(strtod("0x1.8p1", &p) == 3 && strtof("1e-40", 0) > 0 && strtold("1e4000", 0) > 1 && strtoll("-5", 0, 0) == -5 && strtoumax("7", 0, 10) == 7);
	NEED(wcstod(L"2.5", 0) == 2.5 && wcstol(L"12", 0, 10) == 12 && wcstoimax(L"12", 0, 10) == 12 && atoi("5") == 5 && atof("5") == 5);
	qsort(numbers, 3, sizeof *numbers, compare);
	NEED(numbers[0] == 1 && bsearch(&one, numbers, 3, sizeof *numbers, compare) == numbers);
}

static void rest(void)
{
	time_t now = time(0);
	struct tm t;
	char s[100];
	wchar_t w[100];
	void *p = malloc(10);
	volatile double x = -0.5;
	fenv_t env;
	jmp_buf back;
	NEED((p = realloc(p, 100000)) && (free(p), p = calloc(3, 5)) && (free(p), p = aligned_alloc(4096, 4096)));
	free(p);
	NEED(localtime(&now) && gmtime(&now));
	t = *localtime(&now);
	NEED(mktime(&t) == now && asctime(&t) && ctime(&now) && difftime(now, now) == 0 && clock() != (clock_t)-1);
	NEED(strftime(s, sizeof s, "%c %Z %z %G %x %X %p", &t) && wcsftime(w, 100, L"%c %Z", &t));
	NEED(getenv("PATH") && system(0) == 1 && system("exit 3") == 3 << 8);
	srand(1);
	NEED(rand() >= 0 && signal(SIGINT, caught) != SIG_ERR && !raise(SIGINT) && imaxabs(-1) == 1 && div(7, 2).rem == 1);
	NEED(lgamma(x) > 0 && lgammaf(x) > 0 && lgammal(x) > 0 && tgamma(x) < 0 && pow(2, 3 + x) > 5 && sin(x) < 0 && cosl(x) > 0 && expl(x) > 0);
	NEED(creal(cexp(x)) > 0 && creall(cpowl(2, 3)) > 7 && cabs(clog(x)) > 0 && cabsf(ctanhf(x)) > 0 && fma(x, x, x) < 0 && remquo(5, 3, &(int){0}) == -1);
	NEED(!fegetenv(&env) && !feholdexcept(&env) && !feraiseexcept(FE_INEXACT) && fetestexcept(FE_INEXACT) && !feupdateenv(&env) && !fesetround(fegetround()));
	if (!setjmp(back)) longjmp(back, 1);
}

int main(int argc, char **argv)
{
	NEED(functions[0]);
	NEED(!atexit(quit) && !at_quick_exit(quit));
	if (argc > 1) {
		if (argv[1][0] == 'a') abort();
		if (argv[1][0] == 'q') quick_exit(0);
		assert(argc < 2);
	}
	threads();
	streams();
	words();
	rest();
	return 0;
}
