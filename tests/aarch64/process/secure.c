/* What a program started with changed credentials sees. It is run setgid and
 * with some of the standard descriptors closed. */
#define _GNU_SOURCE
#include <errno.h>
#include <fcntl.h>
#include <locale.h>
#include <nl_types.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/auxv.h>
#include <sys/stat.h>
#include <time.h>
#include <unistd.h>

int main(int argc, char **argv)
{
	/* Descriptor 9 is the report; 0 to 2 are under test. */
	char text[4096];
	size_t n = 0;
#define SAY(...) (n += snprintf(text + n, sizeof text - n, __VA_ARGS__))
	for (int fd = 0; fd < 3; fd++) {
		struct stat a, b;
		int open = !fstat(fd, &a);
		stat("/dev/null", &b);
		SAY("fd %d open %d null %d mode %d\n", fd, open, open && a.st_rdev == b.st_rdev && S_ISCHR(a.st_mode),
		    open ? fcntl(fd, F_GETFL) & O_ACCMODE : -1);
	}
	errno = 0;
	SAY("secure %lu", getauxval(AT_SECURE));
	SAY(" errno %d issetugid %d ids %d\n", errno, issetugid(), getgid() != getegid());
	const char *hidden = secure_getenv("PLAIN"), *plain = getenv("PLAIN");
	SAY("env %s %s\n", hidden ? hidden : "none", plain ? plain : "none");
	const char *zones[] = {argv[1], "/etc/localtime", ":/etc/localtime", "UTC-3", "Asia/Tokyo", "./zone", "/no/such", 0};
	for (int i = 0; zones[i]; i++) {
		time_t t = 1700000000;
		setenv("TZ", zones[i], 1);
		struct tm *tm = localtime(&t);
		SAY("zone %d %ld %s %s %s\n", i, tm->tm_gmtoff, tm->tm_zone, tzname[0], tzname[1]);
	}
	errno = 0;
	nl_catd c = catopen("cat", 0);
	SAY("catopen %d %d\n", c == (nl_catd)-1, errno);
	const char *l = setlocale(LC_ALL, "xx");
	SAY("locale %s\n", l ? l : "none");
	write(9, text, n);
	return 0;
}
