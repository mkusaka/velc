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

int main(void)
{
	char label[300];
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
