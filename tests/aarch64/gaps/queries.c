/* sysconf, pathconf and confstr for every name, resource limits, and the file
   times that are given in microseconds. */
#include "gaps.h"
#include <sys/resource.h>
#include <sys/time.h>
#include <utime.h>

static void limits(void)
{
	struct rlimit r;
	static const int which[] = {RLIMIT_NPROC, RLIMIT_NOFILE};
	for (int k = 0; k < 2; k++) for (long n = 100; n >= 25; n -= 25) {
		getrlimit(which[k], &r); r.rlim_cur = n; if (n == 25) r.rlim_max = n;
		R("setrlimit", setrlimit(which[k], &r));
		R("_SC_CHILD_MAX", sysconf(_SC_CHILD_MAX)); R("_SC_OPEN_MAX", sysconf(_SC_OPEN_MAX)); R("getdtablesize", getdtablesize());
	}
	r.rlim_cur = 9; r.rlim_max = 5; R("limit above the maximum", setrlimit(RLIMIT_CORE, &r)); R("no such limit", getrlimit(99, &r)); R("no such limit", setrlimit(-1, &r));
	struct rusage u; R("getrusage", getrusage(77, &u));
}
static void when(const char *path)
{
	struct stat s; lstat(path, &s);
	printf("   %lld.%09ld %lld.%09ld\n", (long long)s.st_atim.tv_sec, s.st_atim.tv_nsec, (long long)s.st_mtim.tv_sec, s.st_mtim.tv_nsec);
}
static void times_of(void)
{
	char dir[] = "/tmp/gapXXXXXX"; mkdtemp(dir); chdir(dir); put("file", "x"); symlink("file", "link"); symlink("none", "hang");
	int fd = open("file", O_RDWR); static const long usec[] = {0, 1, 999999, 1000000, -1, 1073741, 5000000};
	for (int i = 0; i < 7; i++) for (int k = 0; k < 7; k++) {
		struct timeval t[2] = {{100, usec[i]}, {200, usec[k]}}, z[2] = {{1, 0}, {2, 0}};
		printf("usec %ld %ld\n", usec[i], usec[k]);
		futimes(fd, z); R("futimes", futimes(fd, t)); when("file"); R("futimes bad", futimes(-1, t)); R("futimes closed", futimes(99, t));
		lutimes("link", z); R("lutimes", lutimes("link", t)); when("link"); R("lutimes none", lutimes("nofile", t)); R("lutimes under file", lutimes("file/x", t));
		utimes("link", z); R("utimes", utimes("link", t)); when("file"); R("utimes none", utimes("hang", t)); R("futimesat", futimesat(-1, "file", t));
	}
	R("futimes now", futimes(-1, 0)); R("lutimes now", lutimes("nofile", 0));
	unlink("file"); unlink("link"); unlink("hang"); rmdir(dir);
}
int main(void)
{
	for (int i = -3; i < 300; i++) {
		if (i == _SC_AVPHYS_PAGES) continue;
		printf("%d ", i); R("sysconf", sysconf(i));
	}
	R("large name", sysconf(1 << 30)); R("least name", sysconf(INT32_MIN));
	printf("free pages %d\n", sysconf(_SC_AVPHYS_PAGES) > 0 && sysconf(_SC_AVPHYS_PAGES) <= sysconf(_SC_PHYS_PAGES));
	for (int i = -3; i < 40; i++) { printf("%d ", i); R("pathconf", pathconf("/none", i)); R("  fpathconf", fpathconf(-1, i)); }
	for (int i = -3; i < 1200; i++) for (int n = 0; n < 18; n += i < 8 ? 1 : 8) {
		char b[19]; memset(b, '#', 18); b[18] = 0; errno = 0; size_t r = confstr(i, n ? b : 0, n);
		printf("confstr %d %d = %zu errno %d <%s>\n", i, n, r, errno, b);
	}
	times_of();
	limits();
	return 0;
}
