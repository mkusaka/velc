/* Reading from a stream: kind, size of the buffer, length of the contents, contents,
 * then operations of two bytes each. */
#define _GNU_SOURCE
#include <limits.h>
#include <stdio.h>
#include <stdlib.h>
#include <sys/mman.h>
#include <unistd.h>
#include "fuzz.h"

const char *const fuzz_words[] = {"\n\n", "\0", "\0\x20", "\1\n", "\3\5", "\4x", "\5\1", "\6\0", 0};
const size_t fuzz_max = 400;
static int file;
static const char *data;
static size_t size, at;
static unsigned step;
void fuzz_setup(void)
{
	if ((file = memfd_create("stream", 0)) < 0) abort();
}
/* Short counts, and now and then an end or an error that is not the last one. */
static ssize_t get(void *c, char *p, size_t n)
{
	(void)c;
	unsigned way = step++ % 7;
	if (way == 4) return 0;
	if (way == 6) { errno = EIO; return -1; }
	if (way & 1 && n > 3) n = 3;
	if (n > size - at) n = size - at;
	memcpy(p, data + at, n);
	at += n;
	return n;
}
static int seek(void *c, off_t *to, int whence)
{
	(void)c;
	off_t i = *to + (whence == SEEK_CUR ? (off_t)at : whence == SEEK_END ? (off_t)size : 0);
	if (i < 0 || i > (off_t)size) { errno = EINVAL; return -1; }
	at = *to = i;
	return 0;
}
void fuzz_one(void)
{
	static char buffer[300];
	unsigned kind = byte() % 3, room_for = byte();
	size = byte(), at = 0, step = byte();
	if (size > left()) size = left();
	data = copy(part(size), size);
	FILE *f;
	if (!kind) {
		if (ftruncate(file, 0) || pwrite(file, data, size, 0) != (ssize_t)size || lseek(file, 0, SEEK_SET)) abort();
		f = fdopen(dup(file), "r");
	} else if (kind == 1) f = fmemopen((void *)data, size, "r");
	else f = fopencookie(0, "r", (cookie_io_functions_t){.read = get, .seek = seek});
	put_int("open", !!f);
	if (!f) return;
	if (room_for < 200) put_int("setvbuf", setvbuf(f, room_for ? buffer : 0, room_for ? _IOFBF : _IONBF, room_for));
	char *line = 0;
	size_t length = 0;
	for (int i = 0, rooms = 0; i < 40 && rooms < 16 && left(); i++) {
		unsigned what = byte() % 10;
		int x = byte();
		rooms += what == 2 || what == 3;
		errno = 7777;
		if (what < 2) {
			/* musl compares the byte that it reads itself as a char, which is never above 127 here. */
			int unlike = CHAR_MIN < 0 && what && x > CHAR_MAX && memchr(data, x, size);
			if (uncompared("stream-high-delimiter", unlike)) break;
			long r = getdelim(&line, &length, what ? x : '\n', f);
			if (unlike) {
				/* velc ends the line at the first delimiter. */
				if (r > 0 && memchr(line, x, r - 1)) abort();
				break;
			}
			put_int("getdelim", r), put_int("length", length);
			if (r >= 0) put("line", line, r + 1);
		} else if (what == 2) {
			char *to = room(x);
			put_int("fgets", fgets(to, x, f) == to), put("text", to, x);
		} else if (what == 3) {
			size_t one = 1 + x % 5, many = x / 5;
			char *to = room(one * many);
			put_int("fread", fread(to, one, many, f)), put("bytes", to, one * many);
		} else if (what == 4) put_int("ungetc", ungetc(x == 255 ? EOF : x, f));
		else if (what == 5) put_int("fseek", fseek(f, x / 3 - 10, x % 3));
		else if (what == 6) put_int("getc", x & 1 ? getc(f) : getc_unlocked(f));
		else if (what == 7) put_int("ftell", ftell(f));
		else if (what == 8 && x & 1) clearerr(f);
		else if (what == 8) rewind(f);
		else {
			/* Room that is too small, given by the caller. */
			free(line), line = malloc(length = x % 40);
		}
		put_int("errno", errno), put_int("eof", !!feof(f)), put_int("err", !!ferror(f));
	}
	free(line);
	put_int("fclose", fclose(f));
}
