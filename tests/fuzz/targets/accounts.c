/* The readers of /etc/passwd, /etc/group, /etc/shadow and /etc/mtab.
 * what, flags, two bytes of a size, length of a line before the text, key, 0, text of the file */
#define _GNU_SOURCE
#include <fcntl.h>
#include <grp.h>
#include <limits.h>
#include <mntent.h>
#include <pwd.h>
#include <sched.h>
#include <shadow.h>
#include <stdio.h>
#include <stdlib.h>
#include <sys/mount.h>
#include <sys/stat.h>
#include <unistd.h>
#include "fuzz.h"

const char *const fuzz_words[] = {"root:x:0:0:root:/root:/bin/sh\n", "a:b:1:2:c:d:e\n", "wheel:x:10:root,a\n", "g:x:4294967297:,a,,b,\n", "root:$6$x$y:19000:0:99999:7:::\n", "a:x:1:2:3:4:5:6:7\n", "root", "nobody", ":", ",", "\n", "::", ":::::\n", "\0",
	"9223372036854775807", "4294967296", "/dev/sda1 / ext4 rw,noatime 0 1\n", "proc\t/proc\tproc\tdefaults\t0\t0\n", "# comment\n", "\\040", "\\011", "\\134", "\\\\", "\\000", " ", "\t", "\r", "\v", "nosuid", "uid=5", "-1", 0};
const size_t fuzz_max = 300;
enum { PASSWD, GROUP, SECRET, MOUNTS };
static const char *const paths[] = {"/etc/passwd", "/etc/group", "/etc/shadow", "/etc/mtab"};
static char contents[2400], line[2402];
static size_t size;

static void need(int condition) { if (!condition) abort(); }
void fuzz_setup(void)
{
	need(!unshare(CLONE_NEWNS) && !mount("none", "/", 0, MS_REC | MS_PRIVATE, 0) && !mount("etc", "/etc", "tmpfs", 0, 0));
	need(!mkdir("/etc/tcb", 0755) && !mkdir("/etc/tcb/root", 0755));
}
static void gone(const char *path) { unlink(path), rmdir(path); }
static void place(const char *path, int state)
{
	gone(path);
	if (state == 14) return;
	if (state == 15) { need(!mkdir(path, 0755)); return; }
	int fd = open(path, O_WRONLY | O_CREAT | O_TRUNC, 0644);
	need(fd >= 0 && write(fd, contents, size) == (ssize_t)size), close(fd);
}
/* The next line of the file, with a 0 behind it; its length. */
static size_t next(size_t *at)
{
	size_t n = 0;
	while (*at < size && (!n || line[n - 1] != '\n')) line[n++] = contents[(*at)++];
	line[n] = 0;
	return n;
}
/* Whether the second loop of __getgrent_a goes over a 0 inside a line and takes what is behind it for members. */
static int members_pass_zero(void)
{
	for (size_t at = 0, n; (n = next(&at)); ) {
		line[n - 1] = 0;
		char *s = strchr(line + 1, ':');
		if (!s || !(s = strchr(s + 1, ':'))) continue;
		for (s++; *s >= '0' && *s <= '9'; s++);
		if (*s++ != ':' || !*s) continue;
		for (; *s; s++) if (*s == ',' && !*++s && s < line + n - 1) return 1;
	}
	return 0;
}
/* Whether a number of a shadow record is above LONG_MAX. */
static int number_overflows(void)
{
	for (size_t at = 0; next(&at); ) {
		char *s = strchr(line, ':');
		if (!s || !(s = strchr(s + 1, ':'))) continue;
		for (int field = 0; field < 7 && *s == ':'; field++) {
			unsigned long v = 0;
			for (s++; *s >= '0' && *s <= '9'; s++) {
				if (v > (LONG_MAX - (*s - '0')) / 10) return 1;
				v = v * 10 + *s - '0';
			}
		}
	}
	return 0;
}
static size_t length;
static char *written;
static FILE *writer(void) { FILE *f = open_memstream(&written, &length); need(!!f); return f; }
static void show(int r, FILE *f) { put_int("put", r), fclose(f), put("written", written, length), free(written); }

static void put_passwd(struct passwd *p, const char *base, int again)
{
	if (!p) return;
	if (!base) base = p->pw_name;
	put_at("name", p->pw_name, base), put_at("password", p->pw_passwd, base), put_at("gecos", p->pw_gecos, base);
	put_at("dir", p->pw_dir, base), put_at("shell", p->pw_shell, base);
	put_int("uid", p->pw_uid), put_int("gid", p->pw_gid);
	put("record", p->pw_name, p->pw_shell + strlen(p->pw_shell) + 1 - p->pw_name);
	if (again) { FILE *f = writer(); show(putpwent(p, f), f); }
}
static void put_group(struct group *g, const char *base, int again)
{
	if (!g) return;
	if (base) put_at("list", g->gr_mem, base);
	else base = g->gr_name;
	put_at("name", g->gr_name, base), put_at("password", g->gr_passwd, base), put_int("gid", g->gr_gid);
	const char *last = g->gr_passwd;
	for (char **m = g->gr_mem; *m; m++) put_at("member", last = *m, base);
	put("record", g->gr_name, last + strlen(last) + 1 - g->gr_name);
	if (again) { FILE *f = writer(); show(putgrent(g, f), f); }
}
static void put_shadow(struct spwd *s, const char *base, int again)
{
	if (!s) return;
	if (!base) base = s->sp_namp;
	put_at("name", s->sp_namp, base), put_at("password", s->sp_pwdp, base);
	put_text("name", s->sp_namp), put_text("password", s->sp_pwdp);
	put("numbers", &s->sp_lstchg, sizeof *s - offsetof(struct spwd, sp_lstchg));
	if (again) { FILE *f = writer(); show(putspent(s, f), f); }
}
static void put_mount(struct mntent *m, const char *base, const char *key, int again)
{
	if (!m) return;
	if (!base) base = m->mnt_fsname;
	put_at("source", m->mnt_fsname, base), put_at("dir", m->mnt_dir, base), put_at("type", m->mnt_type, base), put_at("options", m->mnt_opts, base);
	put_text("source", m->mnt_fsname), put_text("dir", m->mnt_dir), put_text("type", m->mnt_type), put_text("options", m->mnt_opts);
	put_int("freq", m->mnt_freq), put_int("passno", m->mnt_passno);
	put_at("option", hasmntopt(m, key), m->mnt_opts);
	if (again) { FILE *f = writer(); show(addmntent(f, m), f); }
}

void fuzz_one(void)
{
	unsigned what = byte() % 14, flags = byte(), state = flags & 15, by_id = flags & 16, again = flags & 64;
	size_t room_size = byte();
	room_size |= (byte() & 7) << 8;
	size_t before = byte() * 8;
	/* The line before the text goes over the end of the buffer of the stream; every second one is a part of the first line. */
	size = 0;
	if (before) memset(contents, 'l', size = before);
	if (before & 8) contents[size++] = '\n';
	size_t n = strnlen((const char *)rest(), left());
	char *key = text(rest(), n);
	part(n);
	if (left()) byte();
	memcpy(contents + size, rest(), left()), size += left();
	unsigned id = 0;
	for (const char *s = key; *s >= '0' && *s <= '9'; s++) id = id * 10 + *s - '0';

	int kind = what < 4 ? PASSWD : what < 9 ? GROUP : what < 12 ? SECRET : MOUNTS;
	if (uncompared("accounts-members", kind == GROUP && members_pass_zero())) return;
	if (uncompared("accounts-shadow-number", kind == SECRET && number_overflows())) return;
	const char *path = paths[kind];
	if (kind == SECRET) gone(path), gone("/etc/tcb/root/shadow");
	if (kind == SECRET && flags & 32) path = "/etc/tcb/root/shadow";
	place(path, state);

	FILE *f = 0;
	if (what == 1 || what == 5 || what == 11 || kind == MOUNTS) {
		f = kind == MOUNTS ? setmntent(path, "r") : fopen(path, "r");
		put_int("open", !!f);
		if (!f) return;
	}
	struct passwd pw, *p = 0;
	struct group gr, *g = 0;
	struct spwd sp, *s = 0;
	struct mntent mount, *m = 0;
	char *buffer = 0;
	int r;
	switch (what) {
	case 0: case 1:
		for (int i = 0; i < 6; i++) {
			errno = 7777, p = what ? fgetpwent(f) : getpwent();
			put_int("passwd", errno), put_int("found", !!p), put_passwd(p, 0, again);
			if (!p) break;
		}
		endpwent();
		break;
	case 2:
		buffer = room(room_size);
		r = by_id ? CALL("getpwuid_r", int, getpwuid_r(id, &pw, buffer, room_size, &p)) : CALL("getpwnam_r", int, getpwnam_r(key, &pw, buffer, room_size, &p));
		put_at("result", p, &pw), put_passwd(p, buffer, again);
		if (r || !p) put("buffer", buffer, room_size);
		break;
	case 3:
		errno = 7777, p = by_id ? getpwuid(id) : getpwnam(key);
		put_int("passwd", errno), put_int("found", !!p), put_passwd(p, 0, again);
		break;
	case 4: case 5:
		for (int i = 0; i < 6; i++) {
			errno = 7777, g = what == 5 ? fgetgrent(f) : getgrent();
			put_int("group", errno), put_int("found", !!g), put_group(g, 0, again);
			if (!g) break;
		}
		endgrent();
		break;
	case 6:
		buffer = room(room_size);
		r = by_id ? CALL("getgrgid_r", int, getgrgid_r(id, &gr, buffer, room_size, &g)) : CALL("getgrnam_r", int, getgrnam_r(key, &gr, buffer, room_size, &g));
		put_at("result", g, &gr), put_group(g, buffer, again);
		if (r || !g) put("buffer", buffer, room_size);
		break;
	case 7:
		errno = 7777, g = by_id ? getgrgid(id) : getgrnam(key);
		put_int("group", errno), put_int("found", !!g), put_group(g, 0, again);
		break;
	case 8: {
		int most = room_size & 7, number = most;
		gid_t *groups = room(most * sizeof *groups);
		CALL("getgrouplist", int, getgrouplist(key, room_size >> 3, groups, &number));
		put_int("number", number), put("groups", groups, most * sizeof *groups);
		break;
	}
	case 9:
		buffer = room(room_size);
		CALL("getspnam_r", int, getspnam_r(key, &sp, buffer, room_size, &s));
		put_at("result", s, &sp), put("buffer", buffer, room_size), put_shadow(s, buffer, again);
		break;
	case 10:
		errno = 7777, s = getspnam(key);
		put_int("shadow", errno), put_int("found", !!s), put_shadow(s, 0, again);
		break;
	case 11:
		for (int i = 0; i < 6; i++) {
			errno = 7777, s = fgetspent(f);
			put_int("shadow", errno), put_int("found", !!s), put_shadow(s, 0, again);
			if (!s && feof(f)) break;
		}
		break;
	default:
		if (what == 12) buffer = room(++room_size);
		for (int i = 0; i < 6; i++) {
			errno = 7777, m = what == 12 ? getmntent_r(f, &mount, buffer, room_size) : getmntent(f);
			put_int("mount", errno), put_int("found", !!m), put_int("end", feof(f) != 0);
			if (what == 12) put("buffer", buffer, room_size), put_int("freq", mount.mnt_freq), put_int("passno", mount.mnt_passno);
			put_mount(m, buffer, key, again);
			if (!m && (feof(f) || ferror(f))) break;
		}
	}
	if (f) kind == MOUNTS ? (void)endmntent(f) : (void)fclose(f);
}
