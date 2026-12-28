/* Runs in a private mount namespace whose /etc is an empty tmpfs. */
#include "gaps.h"
#include <shadow.h>

static void show(const char *who, const struct spwd *s, int r, int e)
{
	printf("%s r %d errno %d", who, r, e);
	if (s) printf(" [%s] [%s] %ld %ld %ld %ld %ld %ld %lx", s->sp_namp, s->sp_pwdp, s->sp_lstchg,
		s->sp_min, s->sp_max, s->sp_warn, s->sp_inact, s->sp_expire, s->sp_flag);
	printf("\n");
}
static void both(const char *name)
{
	struct spwd s, *p = (void *)&s;
	char buf[600];
	errno = 0;
	int r = getspnam_r(name, &s, buf, sizeof buf, &p);
	int e = errno;
	show(name, p, r, e);
	errno = 0;
	p = getspnam(name);
	e = errno;
	show(name, p, 0, e);
}

int main(void)
{
	mkdir("/etc", 0755);
	both("root");
	put("/etc/shadow",
		"root:$6$x$y:19000:0:99999:7:::\nempty:::::::0:\nnofields\nuser:x:1:2:3:4:5:6:7\nneg:x:-1:2:3:4:5:6:7\n"
		"short:x:1:2\njunk:x:1a:2:3:4:5:6:7\nextra:x:1:2:3:4:5:6:7:8\nuserx:y:9:9:9:9:9:9:\nuser:second:1:1:1:1:1:1:\n"
		"plus:x:+5:2:3:4:5:6:7\nspace:x: 5:2:3:4:5:6:7\nbig:x:99999999999999999999:2:3:4:5:6:7\nlast:x:1:1:1:1:1:1:");
	static const char *names[] = {"root", "empty", "nofields", "user", "use", "userx", "neg", "short", "junk", "extra", "plus", "space",
		"big", "last", "", ".", "..", "a/b", ".hidden", "nobody", "root:", 0};
	for (int i = 0; names[i]; i++) both(names[i]);
	/* Small buffers. */
	for (int n = 0; n < 340; n += 1) {
		struct spwd s, *p;
		char buf[400];
		errno = 0;
		int r = getspnam_r("root", &s, buf, n, &p);
		int e = errno;
		printf("size %d ", n);
		show("root", p, r, e);
	}
	/* A line longer than the buffer, before and at the wanted entry. */
	char text[4000];
	memset(text, 'l', 1500);
	strcpy(text + 1500, ":x:1:1:1:1:1:1:\nroot:pw:1:2:3:4:5:6:7\n");
	put("/etc/shadow", text);
	both("root");
	text[1500] = 0;
	both(text);
	/* The buffer after a record that is not whole. */
	static const char *damaged[] = {"root:\n", "root:pw\n", "root:pw:\n", "root:pw:1:2\n", "root:pw:1a:2:3:4:5:6:7\n", "root:pw:1:2:3:4:5:6:7:8\n", "root:pw:1:2\nuser:x\n", 0};
	for (int i = 0; damaged[i]; i++) {
		struct spwd s, *p;
		char buf[200];
		memset(buf, '#', sizeof buf);
		put("/etc/shadow", damaged[i]);
		int r = getspnam_r("root", &s, buf, sizeof buf, &p);
		printf("damaged %d r %d %d ", i, r, !p);
		for (int k = 0; k < 40; k++) printf("%02x", (unsigned char)buf[k]);
		printf("\n");
	}
	/* TCB files take precedence. */
	mkdir("/etc/tcb", 0755); mkdir("/etc/tcb/tcbuser", 0755);
	put("/etc/tcb/tcbuser/shadow", "tcbuser:tcb:1:2:3:4:5:6:7\n");
	both("tcbuser");
	mkdir("/etc/tcb/root", 0755);
	both("root");
	mkfifo("/etc/tcb/root/shadow", 0600);
	both("root");
	unlink("/etc/tcb/root/shadow");
	put("/etc/tcb/target", "root:sym:1:2:3:4:5:6:7\n");
	symlink("../target", "/etc/tcb/root/shadow");
	both("root");
}
