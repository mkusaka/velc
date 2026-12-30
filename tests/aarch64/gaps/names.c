#include "gaps.h"
#include "../pty-output.h"
#include <pty.h>
#include <termios.h>
char *gets(char *);
char *cuserid(char *);

static int shape(const char *s, const char *prefix)
{
	return s && !strncmp(s, prefix, strlen(prefix)) && strlen(s) == strlen(prefix) + 6 && access(s, F_OK) && errno == ENOENT;
}
static void child_getpass(void)
{
	char *p = getpass("Secret: ");
	struct termios t;
	if (tcgetattr(0, &t)) _exit(98);
	fprintf(stderr, "<%s> errno-ok lflag %d %d %d\n", p ? p : "(null)", !!(t.c_lflag & ECHO), !!(t.c_lflag & ISIG), !!(t.c_iflag & ICRNL));
	_exit(0);
}
static void pass(const char *label, const char *input, size_t n)
{
	int m;
	char name[64];
	pid_t pid = forkpty(&m, name, 0, 0);
	if (pid < 0) _exit(98);
	if (!pid) child_getpass();
	char out[1000]; size_t have = 0;
	long long deadline = pty_ms(pid) + 5000;
	struct pollfd prompt = {m, POLLIN, 0};
	while (have < 8) {
		int left = deadline - pty_ms(pid);
		if (left <= 0 || poll(&prompt, 1, left) <= 0) pty_fail(pid);
		ssize_t r = read(m, out + have, sizeof out - have);
		if (r <= 0) pty_fail(pid);
		have += r;
	}
	/* Echo is off while the prompt is visible. */
	struct termios t;
	if (pty_ms(pid) >= deadline || tcgetattr(m, &t)) pty_fail(pid);
	printf("%s during %d %d %d %d\n", label, !!(t.c_lflag & ECHO), !!(t.c_lflag & ISIG), !!(t.c_lflag & ICANON), !!(t.c_iflag & INLCR));
	int slave = open(name, O_RDWR | O_NOCTTY), s;
	if (slave < 0 || write(m, input, n) != (ssize_t)n) pty_fail(pid);
	have += pty_output(m, slave, pid, &s, out + have, sizeof out - have);
	close(slave);
	if (WIFEXITED(s) && WEXITSTATUS(s) == 98) _exit(98);
	close(m);
	printf("%s: %zu ", label, have);
	for (size_t i = 0; i < have; i++) printf("%02x", (unsigned char)out[i]);
	printf(" status %d\n", s);
}

int main(int argc, char **argv)
{
	/* tmpnam and tempnam: only the random part differs. */
	char buf[L_tmpnam], *p = tmpnam(buf), *q;
	printf("tmpnam buf %d shape %d\n", p == buf, shape(p, "/tmp/tmpnam_"));
	p = tmpnam(0);
	printf("tmpnam null %d shape %d\n", p != 0, shape(p, "/tmp/tmpnam_"));
	q = tmpnam(0);
	printf("tmpnam same %d\n", p == q);
	q = tempnam("/var", "pre"); printf("tempnam %d\n", shape(q, "/var/pre_"));
	q = tempnam(0, 0); printf("tempnam %d\n", shape(q, "/tmp/temp_"));
	q = tempnam("/", ""); printf("tempnam %d %s\n", shape(q, "//_"), q ? "x" : "null");
	char big[5000]; memset(big, 'a', 4999); big[4999] = 0;
	S("tempnam long prefix", tempnam("/tmp", big));
	S("tempnam long dir", tempnam(big, 0));
	big[4080] = 0; S("tempnam limit", tempnam("/tmp", big));
	for (int n = 4070; n < 4090; n++) {
		memset(big, 'a', 4999); big[n] = 0; errno = 0; q = tempnam("/tmp", big);
		printf("tempnam %d null %d errno %d\n", n, !q, errno);
	}
	char t1[] = "/tmp/mkXXXXXX"; errno = 0; p = mktemp(t1);
	printf("mktemp %d %d\n", p == t1, shape(t1, "/tmp/mk"));
	char t2[] = "/tmp/mkXXXXX", t3[] = "XXXXXXa", t4[] = "/no/such/dXXXXXX", t5[] = "XXX";
	S("mktemp 5", mktemp(t2)); S("mktemp tail", mktemp(t3)); S("mktemp short", mktemp(t5));
	errno = 0; p = mktemp(t4); printf("mktemp nodir %d errno %d\n", shape(p, "/no/such/d"), errno);

	/* gets */
	int fd[2]; pipe(fd);
	write(fd[1], "one\n\nthree four\nend\0x\ntail", 26); close(fd[1]);
	dup2(fd[0], 0); close(fd[0]);
	for (int i = 0; i < 7; i++) {
		char line[64] = "unchanged"; p = gets(line);
		printf("gets %d same %d [%s] eof %d\n", i, p == line, line, feof(stdin));
	}

	/* cuserid */
	char id[L_cuserid + 8]; memset(id, 'z', sizeof id);
	p = cuserid(id); printf("cuserid buf %d [%s] after %d\n", p == id, id, id[L_cuserid]);
	p = cuserid(0); printf("cuserid null [%s]\n", p ? p : "(null)");

	pass("line", "hunter2\n", 8);
	pass("empty", "\n", 1);
	pass("eof", "\4", 1);
	pass("partial eof", "abc\4\4", 5);
	pass("erase", "abx\177c\n", 6);
	char many[300]; memset(many, 'k', 299); many[299] = '\n';
	pass("long", many, 300);
	/* No controlling terminal. */
	fflush(stdout);
	if (!fork()) { setsid(); S("getpass no tty", getpass("x")); fflush(stdout); _exit(0); }
	wait(0);

	/* daemon */
	for (int mode = 0; mode < 4; mode++) {
		pipe(fd); fflush(stdout);
		if (!fork()) {
			chdir("/usr"); close(fd[0]);
			pid_t before = getpid();
			errno = 0;
			int r = daemon(mode & 1, mode >> 1), e = errno;
			char dir[100], link[100] = ""; getcwd(dir, 100);
			struct stat st, null; fstat(0, &st); stat("/dev/null", &null);
			dprintf(fd[1], "daemon %d r %d errno %d dir %s null %d newpid %d sid %d leader %d\n", mode, r, e, dir,
				st.st_rdev == null.st_rdev, getpid() != before, getsid(0) != getpid(), getpgrp() == getpid());
			(void)link; _exit(0);
		}
		close(fd[1]); wait(0);
		char line[400]; ssize_t n = 0, r; while ((r = read(fd[0], line + n, 399 - n)) > 0) n += r; line[n] = 0; printf("%s", line); close(fd[0]);
	}
}
