/* What a target sees. The same object of a target is linked with velc and with
 * musl; both get the same inputs and everything passed to put() must be equal. */
#ifndef FUZZ_H
#define FUZZ_H
#include <errno.h>
#include <stddef.h>
#include <stdint.h>
#include <string.h>

/* Defined by the target. */
extern const char *const fuzz_words[];  /* dictionary, ends with 0 */
extern const size_t fuzz_max;           /* the longest input */
void fuzz_setup(void);                  /* once in each process */
void fuzz_one(void);                    /* one input; reads it with the functions below */

/* The input, from its start. Bytes behind the end are 0. */
unsigned byte(void);
size_t left(void);
const unsigned char *rest(void);        /* the bytes that are left; not guarded */
const unsigned char *part(size_t n);    /* the next n bytes, or 0 if there are fewer */

/* Copies that end directly before a page without access, or begin directly
 * behind one: the harness decides which. They live until the input is done, and
 * it is an error if a call changes them. */
void *copy(const void *bytes, size_t n);
char *text(const void *bytes, size_t n);        /* with a 0 behind; ends at the first 0 */
wchar_t *wide(const unsigned char *bytes, size_t n);  /* one character for a byte below 0x80, two bytes otherwise */
/* Memory for an output, filled with 0xa5, guarded in the same way. The bytes
 * beside it must not change. */
void *room(size_t n);

void put(const char *label, const void *bytes, size_t n);
void put_int(const char *label, long long value);
void put_text(const char *label, const char *s);        /* also a null pointer */
void put_at(const char *label, const void *p, const void *base);  /* an offset, or null */
#define CALL(label, type, call) ({ errno = 7777; type value_ = (call); int error_ = errno; \
	put_int(label, (long long)value_); put_int(label ".errno", error_); errno = error_; value_; })

/* Run work in a process of its own. The result is the signal that ended it, or 0. */
int in_child(void (*work)(void), unsigned long *pc, unsigned long *address);
/* x86-64: whether the work, done again, runs an instruction for which own is false. */
int leaves(void (*work)(void), int (*own)(unsigned long));

/* Exclusions; exclusions.tsv has the reason of each name.
 * uncompared: only velc runs the call, and nothing of the input is compared.
 * undefined: the caller breaks the contract of C; nobody runs the call.
 * endless: musl may not end in the next call. Both run it, and only that is no finding.
 *   The mark holds for musl until the next output, so put it right before the CALL.
 * instead: musl gets another input that has the same answer, since it is wrong on this one. */
int uncompared(const char *name, int condition);
int undefined(const char *name, int condition);
void endless(const char *name, int condition);
int instead(const char *name, int condition);

/* The length of the UTF-8 character at s, or 0 if there is none. */
static inline size_t character(const unsigned char *s, size_t n)
{
	static const unsigned char low[] = {0x80, 0xa0, 0x80, 0x90, 0x80}, high[] = {0xbf, 0xbf, 0x9f, 0xbf, 0x8f};
	size_t length = n ? *s < 0x80 ? 1 : *s < 0xc2 ? 0 : *s < 0xe0 ? 2 : *s < 0xf0 ? 3 : *s < 0xf5 ? 4 : 0 : 0;
	if (!length || length > n) return 0;
	for (size_t i = 1; i < length; i++) if ((s[i] & 0xc0) != 0x80) return 0;
	int row = *s == 0xe0 ? 1 : *s == 0xed ? 2 : *s == 0xf0 ? 3 : *s == 0xf4 ? 4 : 0;
	return length > 1 && (s[1] < low[row] || s[1] > high[row]) ? 0 : length;
}
static inline int all_characters(const unsigned char *s, size_t n)
{
	for (size_t k; n; s += k, n -= k) if (!(k = character(s, n))) return 0;
	return 1;
}
#endif
