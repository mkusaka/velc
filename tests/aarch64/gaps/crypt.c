#include "gaps.h"
#include <crypt.h>

static const char *keys[] = {"", "a", "U*U", "U*U*", "U*U*U", "password", "correct horse battery staple",
	"\xff\xff\xa3" "34\xff\xff\xff\xa3" "345", "\xa3", "0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789chars after 72 are ignored",
	"\x80\x01\xfe", 0};
static const char *settings[] = {
	"", "a", "ab", "..", "zz", "/.", "CC", "a:", ":a", "\x80" "a", "a\n", "*0", "*1", "_", "_J9..CCCC", "_J9..CCCCXBrJUJV154M",
	"_....CCCC", "_/...CC", "_/...CCCC", "_K1..!!!!", "_zz..abcd", "_:...abcd", "$", "$2", "$2a", "$2a$", "$2a$04$", "$2a$05$CCCCCCCCCCCCCCCCCCCCC.",
	"$2a$04$CCCCCCCCCCCCCCCCCCCCC.", "$2b$04$abcdefghijklmnopqrstuu", "$2x$05$/OK.fbVrR/bpIqNJ5ianF.", "$2y$05$/OK.fbVrR/bpIqNJ5ianF.",
	"$2a$05$/OK.fbVrR/bpIqNJ5ianF.CE5elHaaRhuKKKaC3m8Ym", "$2c$05$CCCCCCCCCCCCCCCCCCCCC.", "$2a$03$CCCCCCCCCCCCCCCCCCCCC.", "$2a$32$CCCCCCCCCCCCCCCCCCCCC.",
	"$2a$4$CCCCCCCCCCCCCCCCCCCCC.", "$2a$04$CCCCCCCCCCCCCCCCCCCC", "$2a$04$CCCCCCCCCCCC!CCCCCCCC.", "$1$", "$1$abcd0123$", "$1$abcd0123456$", "$1$ab:d$", "$5$", "$5$rounds=1234$abc0123456789$",
	"$5$rounds=1$abc$", "$5$rounds=01000$abc$", "$5$saltstring", "$6$", "$6$rounds=1234$abc0123456789$", "$6$rounds=x$abc$", "$6$saltstring", "$6$a:b$", "$7$x", "$9$", 0};

static unsigned long long hash(const void *p, size_t n)
{
	const unsigned char *s = p;
	unsigned long long h = 1469598103934665603ull;
	while (n--) h = (h ^ *s++) * 1099511628211ull;
	return h;
}

/* The bounds of the settings and the keys, with errno: strtoul reads the rounds. */
static void bounds(void)
{
	static const char *rounds[] = {"", "0", "999", "1000", "1001", "0000000000000000000000001000", "+1000", "-1", " 1000", "1000 ", "0x400",
		"9999999999", "10000000", "18446744073709551615", "18446744073709551616", "99999999999999999999999999", 0};
	static const char *ends[] = {"$", "", "$$", "$salt", "$sa:lt", "$sa\nlt$", "$0123456789abcdef", "$0123456789abcde:", "$0123456789abcdef:", ":", "x$salt$", 0};
	static const size_t lengths[] = {7, 8, 9, 55, 63, 64, 65, 127, 128, 129, 255, 256, 257, 300, 29999, 30000, 30001, 40000};
	static const char *kinds[] = {"$1$salt$", "$5$rounds=1000$salt$", "$6$rounds=1000$salt$", "_J9..CCCC", "ab", "$2b$04$abcdefghijklmnopqrstuu"};
	static char key[40001], buf[256], label[300];
	struct crypt_data data;
	for (int m = 0; m < 2; m++)
		for (int r = 0; rounds[r]; r++)
			for (int e = 0; ends[e]; e++) {
				snprintf(buf, sizeof buf, "$%c$rounds=%s%s", "56"[m], rounds[r], ends[e]);
				memset(&data, 'u', sizeof data);
				errno = 0;
				char *p = crypt_r("key", buf, &data);
				snprintf(label, sizeof label, "rounds %d %d %d errno %d kept %d", m, r, e, errno, *(char *)&data == 'u');
				S(label, p);
			}
	for (size_t k = 0; k < sizeof lengths / sizeof *lengths; k++)
		for (int i = 0; i < 6; i++) {
			memset(key, 'a' + i, lengths[k]);
			key[lengths[k]] = 0;
			/* The setting is where the result goes, as in crypt(key, crypt(key, salt)). */
			strcpy((char *)&data, kinds[i]);
			char *p = crypt_r(key, (char *)&data, &data);
			snprintf(label, sizeof label, "length %zu %d", lengths[k], i);
			S(label, p);
			if (p == (char *)&data)
				S("again", crypt_r(key, p, &data));
		}
}

int main(void)
{
	char label[300];
	bounds();
	for (int i = 0; settings[i]; i++)
		for (int k = 0; keys[k]; k++) {
			snprintf(label, sizeof label, "crypt %d %d", i, k);
			S(label, crypt(keys[k], settings[i]));
		}
	/* Known answers from the published test vectors. */
	printf("kat des %d\n", !strcmp(crypt("U*U*U*U*", "CC"), "CCX.K.MFy4Ois"));
	printf("kat bsdi %d\n", !strcmp(crypt("U*U*U*U*", "_J9..CCCC"), "_J9..CCCCXBrJUJV154M"));
	printf("kat blowfish %d\n", !strcmp(crypt("U*U", "$2a$05$CCCCCCCCCCCCCCCCCCCCC."),
		"$2a$05$CCCCCCCCCCCCCCCCCCCCC.E5YPO9kmyuRGyh0XouQYb4YMJKvyOeW"));
	struct crypt_data *d = calloc(1, sizeof *d);
	S("crypt_r", crypt_r("test", "ab", d));
	S("crypt_r $6", crypt_r("test", "$6$ab$", d));
	printf("crypt_r inside %d\n", crypt_r("test", "ab", d) == (char *)d);

	/* setkey and encrypt use one byte per bit; only bit 0 counts. */
	unsigned seed = 1;
	char key[64], block[64];
	for (int round = 0; round < 200; round++) {
		for (int i = 0; i < 64; i++) {
			seed = seed * 1103515245 + 12345;
			key[i] = round < 100 ? seed >> 16 & 1 : seed >> 16;
			seed = seed * 1103515245 + 12345;
			block[i] = round < 100 ? seed >> 16 & 1 : seed >> 16;
		}
		errno = 0;
		setkey(key);
		encrypt(block, round & 1);
		printf("des %d %016llx errno %d\n", round, hash(block, 64), errno);
		encrypt(block, !(round & 1));
		printf("inverse %d %016llx\n", round, hash(block, 64));
	}
}
