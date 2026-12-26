/* syslog to a socket in a private /dev, with and without a locale that
   translates the names of the months. */
#include "gaps.h"
#include <locale.h>
#include <sys/socket.h>
#include <sys/un.h>
#include <syslog.h>
#include <time.h>

static int box;
/* A message file with other names for all months, sorted like the C names. */
static void catalog(const char *path)
{
	static const char *const key[] = {"Apr", "Aug", "Dec", "Feb", "Jan", "Jul", "Jun", "Mar", "May", "Nov", "Oct", "Sep"};
	static uint32_t w[200]; uint32_t head[] = {0x950412de, 0, 12, 28, 28 + 96, 0, 0}, at = 28 + 192; memcpy(w, head, 28);
	for (int side = 0; side < 2; side++) for (int i = 0; i < 12; i++) { w[7 + 2 * (12 * side + i)] = side ? 9 : 3; w[8 + 2 * (12 * side + i)] = at; strcpy((char *)w + at, side ? "monthname" : key[i]); at += side ? 10 : 4; }
	int fd = open(path, O_CREAT | O_WRONLY, 0600); write(fd, w, at); close(fd);
}
static void received(const char *what)
{
	char b[1200]; int n = recv(box, b, sizeof b, MSG_DONTWAIT);
	if (n < 0) { printf("%s: nothing\n", what); return; }
	char *time = memchr(b, '>', n); int plain = 0; if (!time || n - (time - b) < 17) { printf("%s: no time\n", what); return; }
	for (int m = 0; m < 12; m++) plain |= !memcmp(time + 1, "JanFebMarAprMayJunJulAugSepOctNovDec" + 3 * m, 3);
	for (int i = 5; i < 16; i++) if (time[i] >= '0' && time[i] <= '9' || i == 5) time[i] = '#';
	if (plain) memcpy(time + 1, "Mon", 3);
	unsigned sum = 0; for (int i = 0; i < n; i++) sum = sum * 31 + (unsigned char)b[i];
	printf("%s: %d sum %u ", what, n, sum); for (int i = 0; i < n && i < 90; i++) putchar(b[i] ? b[i] : '~'); puts(b[n - 1] == '\n' ? "" : "|");
}
static void messages(void)
{
	static char big[1200]; memset(big, 'x', 1199);
	openlog("name", 0, LOG_DAEMON); syslog(LOG_ERR, "text %d", 5); received("plain");
	syslog(LOG_USER | LOG_INFO, "own facility\n"); received("newline"); syslog(LOG_INFO, ""); received("empty"); syslog(1024, "x"); received("too large"); syslog(-1, "x"); received("negative");
	errno = ENOENT; syslog(LOG_ERR, "%m"); received("%m");
	openlog("a name of more than thirty-one bytes", 0, 0); syslog(LOG_ERR, "long"); received("long name"); openlog(0, 0, LOG_MAIL); syslog(LOG_ERR, "none"); received("no name");
	for (int n = 980; n < 1010; n++) { big[n] = 0; syslog(LOG_ERR, "%s", big); received("size"); big[n] = '\n'; big[n + 1] = 0; syslog(LOG_ERR, "%s", big); received("size and newline"); big[n] = big[n + 1] = 'x'; }
	R("mask", setlogmask(LOG_MASK(LOG_ERR))); R("mask 0", setlogmask(0)); syslog(LOG_INFO, "x"); received("masked"); syslog(LOG_ERR, "x"); received("not masked"); setlogmask(255);
	errno = 33; syslog(LOG_ERR, "x"); printf("errno %d\n", errno); received("errno"); closelog();
}
int main(void)
{
	struct sockaddr_un a = {AF_UNIX, "/dev/log"}; box = socket(AF_UNIX, SOCK_DGRAM, 0);
	if (bind(box, (void *)&a, sizeof a)) { printf("no socket %d\n", errno); return 9; }
	puts("## C"); messages();
	catalog("/dev/other"); setenv("MUSL_LOCPATH", "/dev", 1);
	printf("locale %s\n", setlocale(LC_TIME, "other")); struct tm t = {0}; char b[40] = ""; strftime(b, 40, "%b", &t); puts(b);
	puts("## translated"); messages();
	/* A new server takes the place of the old one. */
	syslog(LOG_ERR, "first"); received("first"); close(box); unlink("/dev/log"); syslog(LOG_ERR, "lost");
	box = socket(AF_UNIX, SOCK_DGRAM, 0); bind(box, (void *)&a, sizeof a); syslog(LOG_ERR, "again"); received("again");
	int fd = open("/dev/console", O_CREAT | O_WRONLY, 0600); close(fd); close(box); unlink("/dev/log");
	openlog("console", LOG_CONS, 0); syslog(LOG_ERR, "to the console"); fd = open("/dev/console", O_RDONLY); char c[99] = ""; read(fd, c, 98); printf("console %s", c);
	fflush(stdout); dup2(1, 2); openlog("both", LOG_PERROR, 0); syslog(LOG_ERR, "to the standard error");
	return 0;
}
