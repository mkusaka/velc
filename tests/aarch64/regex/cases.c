/* Prints what regcomp, regexec and regerror do, one line for each call.
   cases table               the hand-written table
   cases limit NUMBER        one large pattern; the status alone is printed
   cases random SEED FIRST N patterns FIRST to FIRST + N of a generator */
#include <locale.h>
#include <regex.h>
#include <signal.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>
#include "table.h"
#include "../../regex-bytes/ascii.h"
#include "../../regex-bytes/later.h"

enum { MATCHES = 10 };

static void quoted(const char *s)
{
    for (; *s; s++)
        if (*s >= 32 && *s < 127 && *s != '"' && *s != '<') putchar(*s);
        else printf("<%02x>", (unsigned char)*s);
}

/* One line. If `other` is there, it has the text that is searched instead of s. */
static void search(regex_t *re, const char *pattern, int cflags, const char *s, size_t n, int eflags, const struct ascii *other)
{
    regmatch_t m[MATCHES + 1];
    for (int i = 0; i <= MATCHES; i++) m[i].rm_so = m[i].rm_eo = -77;
    int status = full_search(re, pattern, other ? other->subject : s, n, m, cflags, eflags);
    for (size_t i = 0; other && i < n; i++) {
        if (m[i].rm_so >= 0) m[i].rm_so = other->at[m[i].rm_so];
        if (m[i].rm_eo >= 0) m[i].rm_eo = other->at[m[i].rm_eo];
    }
    printf(" \"");
    quoted(s);
    printf("\" n%d e%d: %d", (int)n, eflags, status);
    for (int i = 0; i < MATCHES; i++) printf(" %ld,%ld", (long)m[i].rm_so, (long)m[i].rm_eo);
    puts(m[MATCHES].rm_so == -77 ? "" : " OVERRUN");
}

/* With back references and characters of more than one byte musl cannot judge (M98). A line
   with = follows then, with the answer to the same search in ASCII, if there is one. Nor can
   it where it gives up later starts (M100) and the rest of the subject does not tell. */
static void subject(regex_t *re, const char *pattern, int cflags, const char *s, size_t n, int eflags)
{
    static struct ascii other;
    int back = has_reference(pattern), high = 0;
    regex_t ascii;
    search(re, pattern, cflags, s, n, eflags, 0);
    for (const char *p = s; *p; p++) high |= (unsigned char)*p > 127;
    if (!back) return;
    if (!later_known(pattern, s)) { puts("= none"); return; }
    if (!high || MB_CUR_MAX == 1) return;
    if (!ascii_search(&other, pattern, s, cflags) || regcomp(&ascii, other.pattern, cflags)) { puts("= none"); return; }
    printf("=");
    search(&ascii, other.pattern, cflags, s, n, eflags, &other);
    regfree(&ascii);
}

/* Returns whether the pattern was compiled. */
static int compile(regex_t *re, const char *pattern, int cflags)
{
    memset(re, 0x55, sizeof *re);
    int status = regcomp(re, pattern, cflags);
    printf("/");
    quoted(pattern);
    printf("/ c%d: %d", cflags, status);
    if (!status) printf(" nsub %zu", re->re_nsub);
    puts("");
    return !status;
}

static void run_table(void)
{
    char part[1024];
    regex_t re;
    for (int utf = 0; utf < 2; utf++) {
        printf("locale %s\n", setlocale(LC_ALL, utf ? "C.UTF-8" : "C"));
        for (size_t i = 0; i < sizeof table / sizeof *table; i++)
            for (int cflags = 0; cflags < 16; cflags++) {
                if (!compile(&re, table[i].pattern, cflags)) continue;
                for (const char *s = table[i].subjects;; s++) {
                    size_t len = strcspn(s, "\1");
                    memcpy(part, s, len);
                    part[len] = 0;
                    for (int eflags = 0; eflags < 4; eflags++) subject(&re, table[i].pattern, cflags, part, MATCHES, eflags);
                    subject(&re, table[i].pattern, cflags, part, 0, 0);
                    subject(&re, table[i].pattern, cflags, part, 1, 0);
                    subject(&re, table[i].pattern, cflags, part, 2, 0);
                    s += len;
                    if (!*s) break;
                }
                regfree(&re);
            }
    }
    for (int code = -2; code < 17; code++) {
        char text[64];
        for (size_t size = 0; size < 64; size += size < 3 ? 1 : 12) {
            memset(text, '#', sizeof text);
            size_t need = regerror(code, 0, text, size);
            printf("error %d size %zu: %zu %.*s\n", code, size, need, size ? 64 : 1, text);
        }
    }
}

/* PART repeated COUNT times between two texts. The reference overflows its
   stack on some of these, so each one runs in a process of its own. */
static const struct { const char *before, *part, *after; unsigned count; int cflags; } limits[] = {
    {"", "a", "", 1000, 1}, {"", "a", "", 40000, 1}, {"", "a", "", 146000, 1}, {"", "a", "", 146500, 1}, {"", "a", "", 146500, 9}, {"", "a", "", 300000, 9}, {"", "a", "", 600000, 9},
    {"", "a|", "b", 1000, 1}, {"", "a\\|", "b", 128000, 0}, {"", "(a)", "", 300, 1}, {"", "(", "", 341332, 1}, {"", "(", "", 341334, 1}, {"", "\\(", "", 341334, 0},
    {"((((((((((((((((((((", "a", "))))))))))))))))))))", 3, 1}, {"a", "*", "", 1000, 1}, {"a", "?", "", 100000, 9}, {"", "(a*)*", "", 100, 1},
    {"[", "b", "a]", 2000, 2}, {"[", "b", "a]", 32768, 0}, {"[^", "b", "a]", 32766, 0}, {"[^", "b", "a]", 32767, 0}, {"[", "b", "a]", 16384, 2},
    {"[^", "[:digit:]", "]", 64, 0}, {"[^", "[:digit:]", "]", 65, 0}, {"[", "[:digit:]", "a]", 65, 0}, {"(a{255}){", "2", "}", 2, 1}, {"((a{20}){20}){", "2", "}", 1, 1}, {"(a|b){255}", "", "", 0, 1},
    {"(((a{0,9}){0,9}){0,9})", "b", "", 3, 1}, {"\\(a\\)", "\\1", "", 5000, 0}, {"(x+x+)+", "y", "", 1, 1}, {"((a*)*b?)*", "c", "", 1, 1},
};

static int run_limit(unsigned number)
{
    static char pattern[1 << 21], text[200001];
    regex_t re;
    regmatch_t m[4] = {{0}};
    if (number >= sizeof limits / sizeof *limits) return 3;
    strcpy(pattern, limits[number].before);
    size_t at = strlen(pattern), part = strlen(limits[number].part);
    for (unsigned i = 0; i < limits[number].count; i++, at += part) memcpy(pattern + at, limits[number].part, part);
    strcpy(pattern + at, limits[number].after);
    int status = regcomp(&re, pattern, limits[number].cflags);
    printf("limit %u: %d\n", number, status);
    if (status) return 0;
    fflush(stdout);
    /* Linear in the length of the subject without back references, but every
       state can be active: large patterns get a short subject. */
    size_t length = limits[number].count <= 2 ? 200000 : 300;
    for (int kind = 0; kind < 3; kind++) {
        memset(text, "axb"[kind], length);
        status = regexec(&re, text, 4, m, 0);
        printf("limit %u %c: %d", number, "axb"[kind], status);
        for (int i = 0; i < 4; i++) printf(" %ld,%ld", (long)m[i].rm_so, (long)m[i].rm_eo);
        puts("");
    }
    regfree(&re);
    return 0;
}

static unsigned long long state;

static unsigned below(unsigned n)
{
    state = state * 6364136223846793005ull + 1442695040888963407ull;
    return (unsigned)(state >> 33) % n;
}

static char *put(char *p, const char *s)
{
    size_t n = strlen(s);
    memcpy(p, s, n + 1);
    return p + n;
}

static const char *pick(const char *const *list, unsigned n) { return list[below(n)]; }
#define PICK(list) pick(list, sizeof list / sizeof *list)

static char *expression(char *p, int ere, int depth);

static char *atom(char *p, int ere, int depth)
{
    static const char *const plain[] = {"a", "b", "c", "a", "b", ".", "ab"};
    static const char *const sets[] = {"[ab]", "[^a]", "[b-c]", "[[:alpha:]]", "[^[:alpha:]]", "[]a]", "[a", "[^b-]", "[\xc3\xa9" "a]"};
    static const char *const others[] = {"^", "$", "\\<", "\\>", "\\b", "\\B", "\\w", "\\W", "\\s", "\\n", "\xc3\xa9", "\\x61", "\\.", "*", "{", "\xe6\x9d\xb1", "\\"};
    static const char *const refs[] = {"\\1", "\\1", "\\2", "\\3"};
    unsigned kind = below(100);
    if (kind < 25 && depth > 0) {
        p = put(p, ere ? "(" : "\\(");
        p = expression(p, ere, depth - 1);
        return put(p, below(60) ? ere ? ")" : "\\)" : "");
    }
    if (kind < 80) return put(p, PICK(plain));
    if (kind < 88) return put(p, PICK(sets));
    if (kind < 94) return put(p, PICK(others));
    return put(p, ere ? "b" : PICK(refs));
}

static char *expression(char *p, int ere, int depth)
{
    static const char *const ere_repeat[] = {"*", "*", "+", "?", "{2}", "{0,2}", "{1,3}", "{2,}", "{0}", "{2,1}"};
    static const char *const bre_repeat[] = {"*", "*", "\\+", "\\?", "\\{2\\}", "\\{0,2\\}", "\\{1,3\\}", "\\{2,\\}", "\\{0\\}", "\\{2"};
    for (int branches = 1 + (below(3) == 0) + (below(9) == 0); branches; branches--) {
        for (int atoms = below(12) ? 1 + below(3) : 0; atoms; atoms--) {
            p = atom(p, ere, depth);
            if (below(5) < 2) p = put(p, ere ? PICK(ere_repeat) : PICK(bre_repeat));
        }
        if (branches > 1) p = put(p, ere ? "|" : "\\|");
    }
    return p;
}

/* Back references can take exponential time. The runner skips the pattern. */
static void stuck(int signal)
{
    (void)signal;
    static const char note[] = "UNDECIDED\n";
    fflush(stdout);
    write(1, note, sizeof note - 1);
    _exit(9);
}

static void run_random(unsigned long long seed, unsigned first, unsigned n)
{
    static const char *const pieces[] = {"a", "b", "c", "a", "b", "aa", "ab", "ba", "a", "b", "_", " ", "\n", "\xc3\xa9", "\xe6\x9d\xb1", "\xff"};
    char pattern[1024], text[128];
    regex_t re;
    for (unsigned i = first; i < first + n; i++) {
        state = (seed << 32) + i;
        below(1);
        setlocale(LC_ALL, below(2) ? "C.UTF-8" : "C");
        int cflags = below(2) | (below(6) == 0) << 1 | (below(5) == 0) << 2 | (below(12) == 0) << 3;
        *pattern = 0;
        expression(pattern, cflags & REG_EXTENDED, 3);
        printf("#%u ", i);
        fflush(stdout);
        alarm(2);
        if (!compile(&re, pattern, cflags)) continue;
        for (int j = 0; j < 5; j++) {
            /* Most subjects are plain letters. */
            unsigned kinds = below(3) ? 10 : sizeof pieces / sizeof *pieces - (below(8) != 0);
            char *p = text;
            *p = 0;
            for (int k = below(10); k; k--) p = put(p, pick(pieces, kinds));
            subject(&re, pattern, cflags, text, MATCHES, below(4) ? 0 : below(4));
            fflush(stdout);
        }
        regfree(&re);
    }
}

int main(int argc, char **argv)
{
    signal(SIGALRM, stuck);
    if (argc == 2) run_table();
    else if (argc == 3) return run_limit(atoi(argv[2]));
    else if (argc == 5) run_random(strtoull(argv[2], 0, 0), atoi(argv[3]), atoi(argv[4]));
    else return 2;
    return ferror(stdout) || fflush(stdout);
}
