/* flags, offset, words. WRDE_NOCMD is always set. */
#include <stdlib.h>
#include <sys/resource.h>
#include <wordexp.h>
#include "fuzz.h"

const char *const fuzz_words[] = {"$", "${", "}", "$V", "${V}", "${V:-x}", "${N?}", "$((", "))", "$((1+2))", "`", "$(", "(", ")", "'", "\"", "\\", " ", "\t", "\n", "*", "~", "|", "&", ";", "<", ">", "#", "$EMPTY", "'$V'", "\"$V\"", 0};
const size_t fuzz_max = 60;
/* run.py starts this target in a namespace of processes; it cannot write files either. */
void fuzz_setup(void)
{
	if (setrlimit(RLIMIT_FSIZE, &(struct rlimit){0, 0})) abort();
	setenv("HOME", "/nowhere", 1), setenv("IFS", " \t\n", 1);
}
void fuzz_one(void)
{
	int flags = byte() & (WRDE_DOOFFS | WRDE_UNDEF | WRDE_SHOWERR), offset = byte() % 4;
	char *s = text(rest(), left());
	int own = 0;
	for (const char *p = s; *p; p++) if (*p == '$') { const char *q = p + 1; while (*q == '{' || *q == '#') q++; own |= *q == '$' || !strncmp(q, "PPID", 4); }
	/* In an arithmetic expression a name may stand without a dollar. */
	if (undefined("wordexp-process", own || strstr(s, "PPID"))) return;
	wordexp_t w;
	memset(&w, 0, sizeof w);
	w.we_offs = offset;
	int r = CALL("wordexp", int, wordexp(s, &w, flags | WRDE_NOCMD));
	put_int("count", w.we_wordc);
	if (r) return;
	size_t from = flags & WRDE_DOOFFS ? offset : 0;
	for (size_t i = 0; i <= from + w.we_wordc; i++) put_text("word", w.we_wordv ? w.we_wordv[i] : "no list");
	wordfree(&w);
}
