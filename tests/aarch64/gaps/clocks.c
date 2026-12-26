/* Clocks, sleeping and file times, mostly with arguments that fail; and the
   locks of streams between threads. */
#define ERRNO_ON_FAILURE 1
#include "gaps.h"
#include <fenv.h>
#include <limits.h>
#include <pthread.h>
#include <sys/time.h>
#include <sys/timeb.h>
#include <sys/times.h>
#include <time.h>
#include <utime.h>

static const struct timespec none = {0, 0};
static struct timespec odd[] = {{0, -1}, {0, 1000000000}, {-1, 0}, {0, 999999999 + 1L}, {LONG_MIN, 0}, {0, LONG_MIN}, {0, 0}, {0, 1000}};

static void clocks(void)
{
	char name[60];
	for (int c = -20; c < 24; c++) {
		struct timespec t = {-7, -7}, r = {-7, -7}, left = {-7, -7};
		int g = clock_gettime(c, &t), ge = errno, s = clock_getres(c, &r), se = errno;
		printf("clock %d: %d %d %d, %d %d %d %d, %d, %d\n", c, g, g ? ge : 0, t.tv_nsec >= 0, s, s ? se : 0,
		       (int)r.tv_sec, (int)r.tv_nsec, clock_getres(c, 0), clock_nanosleep(c, 0, &none, 0));
		for (size_t i = 0; i < sizeof odd / sizeof *odd; i++) {
			/* A sleeping process uses no time of its own. */
			if (i == 7 && (c < 0 || c == CLOCK_PROCESS_CPUTIME_ID)) continue;
			printf(" %d %d", clock_nanosleep(c, 0, &odd[i], &left), clock_nanosleep(c, TIMER_ABSTIME, &odd[i], &left));
			/* No valid time is given, as the test may run as root. */
			if (i < 6 && c != 0) printf(" %d", clock_settime(c, &odd[i]) ? 0 : 1);
		}
		printf(" flags %d left %d\n", clock_nanosleep(c, 77 & ~TIMER_ABSTIME, &none, &left), (int)left.tv_sec);
	}
	for (size_t i = 0; i < sizeof odd / sizeof *odd; i++) R("nanosleep", nanosleep(&odd[i], 0));
	R("settime", clock_settime(CLOCK_REALTIME, &odd[1]));
	clockid_t id = 99;
	pid_t child = fork();
	if (!child) { pause(); _exit(0); }
	int d = clock_getcpuclockid(child, &id);
	printf("child %d %d\n", d, id == (-child - 1) * 8 + 2);
	R("child clock", clock_gettime(id, &(struct timespec){0}));
	kill(child, SIGKILL);
	waitpid(child, 0, 0);
	id = 99;
	R("dead", clock_getcpuclockid(child, &id));
	R("negative", clock_getcpuclockid(-5, &id));
	R("largest", clock_getcpuclockid(INT_MAX, &id));
	printf("untouched %d\n", id);
	R("self", clock_getcpuclockid(0, &id));
	printf("id %d\n", id);
	for (int b = -2; b < 5; b++) {
		struct timespec t = {-7, -7};
		sprintf(name, "timespec_get %d", b);
		R(name, timespec_get(&t, b));
		printf("%d\n", t.tv_sec == -7);
	}
	struct timeval v = {0};
	struct timeb b;
	memset(&b, 0x5a, sizeof b);
	time_t now = time(0), stored = 0;
	R("null time", gettimeofday(0, 0));
	R("gettimeofday", gettimeofday(&v, (void *)1));
	R("ftime", ftime(&b));
	printf("%d %d %d %d %d\n", v.tv_sec - now < 9, b.time - now < 9, b.millitm < 1000, b.timezone, b.dstflag);
	printf("%d %d %d %d\n", time(&stored) - now < 9, stored - now < 9, clock() >= 0, times(0) != -1);
}

static void differences(void)
{
	static const time_t t[] = {0, 1, -1, 1L << 53, (1L << 53) + 1, (1L << 53) + 3, -(1L << 53) - 1, LONG_MAX, LONG_MIN, LONG_MAX - 511};
	static const int modes[] = {FE_TONEAREST, FE_UPWARD, FE_DOWNWARD, FE_TOWARDZERO};
	for (int m = 0; m < 4; m++) for (size_t i = 0; i < 10; i++) {
		volatile time_t a = t[i], b = i & 1 ? 0 : -1;
		if (a == LONG_MAX) b = 0;
		fesetround(modes[m]);
		feclearexcept(FE_ALL_EXCEPT);
		double x = difftime(a, b);
		int e = fetestexcept(FE_ALL_EXCEPT);
		fesetround(FE_TONEAREST);
		printf("%a %d\n", x, e);
	}
}

static void files(void)
{
	struct stat s;
	struct utimbuf u[] = {{5, 7}, {-1, -9}, {0x100000000, 0xffffffff}, {LONG_MAX, LONG_MIN}};
	put("f", "x");
	for (int i = 0; i < 4; i++) {
		R("utime", utime("f", &u[i]));
		stat("f", &s);
		printf("%lld %ld %lld %ld\n", (long long)s.st_atim.tv_sec, s.st_atim.tv_nsec, (long long)s.st_mtim.tv_sec, s.st_mtim.tv_nsec);
	}
	R("utime now", utime("f", 0));
	stat("f", &s);
	printf("%d\n", s.st_mtim.tv_sec > 1000000000);
	R("missing", utime("g", 0));
	R("empty", utime("", &u[0]));
	R("null", utime(0, &u[0]));
	mkdir("d", 0700);
	put("d/e", "y");
	R("rename", rename("f", "g"));
	R("rename missing", rename("f", "g"));
	R("rename to directory", rename("g", "d"));
	R("rename from directory", rename("d", "g"));
	R("rename empty", rename("", "g"));
	R("rename null", rename(0, "g"));
	R("rename inside", rename("d", "d/x"));
	R("rename same", rename("g", "g"));
	mkdir("h", 0700);
	put("h/e", "y");
	R("rename full", rename("d", "h"));
}

static FILE *f;
static pthread_barrier_t step;
static volatile int entered;
static void *other(void *p)
{
	(void)p;
	pthread_barrier_wait(&step);
	printf("other try %d\n", ftrylockfile(f));
	pthread_barrier_wait(&step);
	pthread_barrier_wait(&step);
	printf("after one unlock %d\n", ftrylockfile(f));
	pthread_barrier_wait(&step);
	fputs("B", f);
	entered = 1;
	flockfile(f);
	fputs("C", f);
	pthread_barrier_wait(&step);
	usleep(20000);
	fputs("D", f);
	funlockfile(f);
	return 0;
}
static void locks(void)
{
	pthread_t t;
	f = fopen("lock", "w+");
	pthread_barrier_init(&step, 0, 2);
	/* The lock is taken before there is a second thread. */
	printf("lock %d\n", ftrylockfile(f));
	pthread_create(&t, 0, other, 0);
	flockfile(f);
	printf("again %d\n", ftrylockfile(f));
	pthread_barrier_wait(&step);
	pthread_barrier_wait(&step);
	funlockfile(f);
	fputs("a", f);
	funlockfile(f);
	pthread_barrier_wait(&step);
	pthread_barrier_wait(&step);
	usleep(20000);
	printf("waits %d\n", !entered);
	putc_unlocked('b', f);
	funlockfile(f);
	pthread_barrier_wait(&step);
	fputs("e", f);
	pthread_join(t, 0);
	char s[20] = "";
	rewind(f);
	printf("text %s", fgets(s, 20, f));
	printf(" free %d\n", ftrylockfile(f));
	funlockfile(f);
	fclose(f);
}

int main(void)
{
	alarm(40);
	setvbuf(stdout, 0, _IOLBF, 0);
	clocks();
	differences();
	files();
	locks();
}
