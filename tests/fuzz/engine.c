/* Coverage-guided differential fuzzing with two workers (shared.h).
 * usage: engine fuzz   VELC MUSL OUT SECONDS SEED LIMIT FILE...
 *        engine replay VELC MUSL OUT 0       0    LIMIT FILE...
 * VELC and MUSL are the workers of one target, LIMIT is the processor time of one
 * input in milliseconds, and FILE holds inputs, one in a line (escaped, see
 * save_line). OUT gets
 *   corpus.txt    fuzz: the smallest set found that keeps the coverage
 *   findings.txt  each distinct finding, minimised, with both results
 *   slowest.txt   the input with the largest ratio of the times
 *   edges         one byte for each edge of the instrumented units: reached?
 *   counters      what a worker built with -Cinstrument-coverage leaves
 * The last line on stdout is a JSON object. The exit status is 1 if there are
 * findings and 2 for an error of the engine.
 *
 * The worker of velc decides which inputs reach something new; this program
 * mutates, compares, restarts dead workers and stops those that do not end. */
#define _GNU_SOURCE
#include <errno.h>
#include <fcntl.h>
#include <linux/futex.h>
#include <signal.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <sys/prctl.h>
#include <sys/syscall.h>
#include <sys/wait.h>
#include <time.h>
#include <unistd.h>
#include "shared.h"

static struct shared *S;
static const char *program[2], *out_dir;
static pid_t child[2];
static int shared_fd;
static unsigned limit_ms, velc_starts, musl_interruptions;

static void fail(const char *what) { fprintf(stderr, "engine: %s: %s\n", what, strerror(errno)); exit(2); }
static double seconds(void)
{
	struct timespec t;
	clock_gettime(CLOCK_MONOTONIC, &t);
	return t.tv_sec + t.tv_nsec / 1e9;
}
/* Processor time of a worker: on a busy machine the time of the clock says nothing. */
static double used_by(pid_t p)
{
	clockid_t c;
	struct timespec t;
	return clock_getcpuclockid(p, &c) || clock_gettime(c, &t) ? 0 : t.tv_sec + t.tv_nsec / 1e9;
}
static uint64_t random_state;
static unsigned below(unsigned n)
{
	random_state ^= random_state << 13, random_state ^= random_state >> 7, random_state ^= random_state << 17;
	return n ? (random_state >> 13) % n : 0;
}

/* Workers */
static unsigned state_of(int w) { return __atomic_load_n(&S->state[w], __ATOMIC_SEQ_CST); }
static void set_state(int w, unsigned v)
{
	__atomic_store_n(&S->state[w], v, __ATOMIC_SEQ_CST);
	syscall(SYS_futex, &S->state[w], FUTEX_WAKE, 1, 0, 0, 0);
}
static void start(int w)
{
	/* Diagnostic reruns also discard all counters of the previous worker. */
	if (w == VELC) velc_starts++;
	S->state[w] = ASLEEP;
	pid_t parent = getpid();
	if ((child[w] = fork()) < 0) fail("fork");
	if (child[w]) return;
	prctl(PR_SET_PDEATHSIG, SIGKILL);
	if (getppid() != parent) _exit(1);
	/* The worker leads a group, so that its own children end with it. */
	setpgid(0, 0);
	if (dup2(shared_fd, SHARED_FD) < 0) _exit(1);
	/* A target may make files there. */
	if (chdir(out_dir)) _exit(1);
	char *const environment[] = {"PATH=/usr/sbin:/usr/bin:/sbin:/bin", "HOME=/root", "V=value of v", "EMPTY=", 0};
	execle(program[w], program[w], w == VELC ? "0" : "1", (char *)0, environment);
	_exit(1);
}
static void stop(int w)
{
	if (!child[w]) return;
	kill(-child[w], SIGKILL), kill(child[w], SIGKILL);
	if (waitpid(child[w], 0, 0) != child[w]) fail("waitpid");
	child[w] = 0;
}
/* Whether worker w still lives and works on input i. It is halted then and writes nothing until stop.
   One that does not halt within a second, for example in a system call that only a kill ends, is no such worker. */
static int halted(int w, unsigned i)
{
	int status;
	kill(child[w], SIGSTOP);
	for (int n = 0; n < 100; n++) {
		pid_t p = waitpid(child[w], &status, WUNTRACED | WNOHANG);
		if (p < 0) fail("waitpid");
		if (p && !WIFSTOPPED(status)) return child[w] = 0;
		if (p) return state_of(w) == WORK && __atomic_load_n(&S->at[w], __ATOMIC_SEQ_CST) == i;
		nanosleep(&(struct timespec){0, 10000000}, 0);
	}
	return 0;
}

/* Run what is in S->in[0..count]. */
static void run_batch(unsigned count, unsigned limit)
{
	unsigned at[2] = {-1u, -1u};
	double since[2] = {0}, used[2] = {0};
	S->count = count;
	for (int w = 0; w < 2; w++) {
		if (!child[w]) start(w);
		S->first[w] = 0, S->at[w] = 0;
		/* What a dead worker leaves behind must not be an earlier result. */
		for (unsigned i = 0; i < count; i++) S->result[w][i] = (struct result){0};
		set_state(w, WORK);
	}
	for (int w = 0; w < 2; ) {
		unsigned state = state_of(w);
		if (state == ASLEEP) { w++; continue; }
		if (state == WORK) syscall(SYS_futex, &S->state[w], FUTEX_WAIT, WORK, &(struct timespec){0, 10000000}, 0, 0);
		state = state_of(w);
		if (state == ASLEEP) continue;
		unsigned i = __atomic_load_n(&S->at[w], __ATOMIC_SEQ_CST);
		int status, late = 0, at_limit = 0, gone = waitpid(child[w], &status, WNOHANG) == child[w];
		double now = seconds();
		if (state == DEAD || gone) {
			/* Also a worker that ends without its handler, for example by exit(). */
			S->result[w][i].flags |= DIED;
			if (state != DEAD) S->result[w][i].signal = WIFSIGNALED(status) ? WTERMSIG(status) : 1000 + WEXITSTATUS(status);
			if (state != DEAD && WIFEXITED(status) && (WEXITSTATUS(status) == 2 || WEXITSTATUS(status) == 99 || WEXITSTATUS(status) == 1)) {
				fprintf(stderr, "engine: %s cannot work (status %d)\n", program[w], WEXITSTATUS(status));
				exit(2);
			}
		} else if (at[w] != i) { at[w] = i, since[w] = now, used[w] = used_by(child[w]); continue; }
		else if (used_by(child[w]) - used[w] < (w == MUSL && S->result[w][i].flags & ENDLESS ? limit / 1e4 : limit / 1e3) && now - since[w] < limit / 1e3 * 30) continue; /* the second is for a call that sleeps */
		else late = 1;
		if (gone) child[w] = 0;
		/* The worker may have gone on, ended or been killed by others since: then the limit is not why it ends. */
		if (late && w == MUSL && S->result[VELC][i].flags & S->result[w][i].flags & ENDLESS) at_limit = halted(w, i);
		stop(w);
		/* Only now nobody else writes the flags. */
		if (late) S->result[w][i].flags |= LATE;
		start(w);
		/* Expected is only a timeout inside the marked call of a documented endless input. */
		if (w == MUSL && !(at_limit && S->result[VELC][i].flags & S->result[w][i].flags & ENDLESS)) musl_interruptions++;
		at[w] = -1u;
		S->first[w] = i + 1, S->at[w] = i + 1;
		if (i + 1 >= count) w++; else set_state(w, WORK);
	}
}

/* Records of an output */
struct record { const char *label; const unsigned char *bytes; uint32_t size; };
static int next_record(int w, unsigned i, uint32_t *at, struct record *r)
{
	uint32_t size = S->result[w][i].size;
	const unsigned char *o = S->out[w][i];
	if (size > OUTPUT_MAX) size = OUTPUT_MAX;
	if (*at >= size) return 0;
	size_t n = strnlen((const char *)o + *at, size - *at);
	if (*at + n + 5 > size) return 0;
	r->label = (const char *)o + *at;
	memcpy(&r->size, o + *at + n + 1, 4);
	r->bytes = o + *at + n + 5;
	if (r->size > size - (r->bytes - o)) r->size = size - (r->bytes - o);
	*at = r->bytes + r->size - o;
	return 1;
}
/* What is wrong with input i, as a key without its values. */
static int verdict(unsigned i, char key[128])
{
	const struct result *v = &S->result[VELC][i], *m = &S->result[MUSL][i];
	*key = 0;
	if (v->flags & DIED) snprintf(key, 128, "velc dies (signal %u)%s", v->signal, v->flags & UNCOMPARED ? " on an excluded input" : "");
	else if (v->flags & LATE && (!(m->flags & LATE) || v->flags & ENDLESS)) snprintf(key, 128, "velc does not end");
	else if (v->flags & UNCOMPARED) return 0;
	else if (m->flags & DIED) snprintf(key, 128, "musl dies (signal %u)", m->signal);
	else if (m->flags & LATE && !(v->flags & LATE) && v->flags & m->flags & ENDLESS) return 0;
	else if (m->flags & LATE && !(v->flags & LATE)) snprintf(key, 128, "musl does not end");
	else if (v->flags & LATE) return 0;
	else if (v->size != m->size || v->rest != m->rest || memcmp(S->out[VELC][i], S->out[MUSL][i], v->size < OUTPUT_MAX ? v->size : OUTPUT_MAX)) {
		uint32_t a = 0, b = 0;
		struct record x = {"end", 0, 0}, y = x;
		for (;;) {
			int p = next_record(VELC, i, &a, &x), q = next_record(MUSL, i, &b, &y);
			if (!p || !q || strcmp(x.label, y.label)) break;
			if (x.size != y.size || memcmp(x.bytes, y.bytes, x.size)) break;
		}
		snprintf(key, 128, "differs: %s", x.label);
	}
	return *key != 0;
}

/* Inputs as text */
static void save_bytes(FILE *f, const unsigned char *b, size_t n)
{
	for (size_t i = 0; i < n; i++)
		if (b[i] == '\\') fputs("\\\\", f);
		else if (b[i] < 32 || b[i] > 126 || (!i && b[i] == '#')) fprintf(f, "\\x%02x", b[i]);
		else putc(b[i], f);
}
static size_t load_bytes(const char *s, unsigned char *b)
{
	size_t n = 0;
	for (; *s && *s != '\n' && n < INPUT_MAX; n++)
		if (*s != '\\') b[n] = *s++;
		else if (s[1] == 'x') { b[n] = strtoul((char[]){s[2], s[3], 0}, 0, 16); s += 4; }
		else b[n] = s[1], s += 2;
	return n;
}
struct input { unsigned char *bytes; uint32_t size; uint64_t cost; };
struct set { struct input *at; size_t count, room; };
static void add(struct set *s, const unsigned char *b, size_t n)
{
	if (s->count == s->room && !(s->at = realloc(s->at, (s->room = s->room * 2 + 64) * sizeof *s->at))) fail("memory");
	unsigned char *p = malloc(n + 1);
	if (!p) fail("memory");
	memcpy(p, b, n);
	s->at[s->count++] = (struct input){p, n, 0};
}
static void load(struct set *s, const char *path)
{
	static unsigned char b[INPUT_MAX];
	FILE *f = fopen(path, "r");
	char *line = 0;
	size_t room = 0;
	if (!f) fail(path);
	while (getline(&line, &room, f) > 0) if (*line != '#') { size_t n = load_bytes(line, b); add(s, b, n); }
	free(line);
	fclose(f);
}
static void give(unsigned i, const unsigned char *b, size_t n) { memcpy(S->in[i], b, n); S->sizes[i] = n; }

/* Findings */
static unsigned long executions, died, late, excluded[NAMES];
static struct { char key[128]; unsigned long count; unsigned kept; } keys[256];
static unsigned key_count;
static FILE *findings;
static void show_record(const struct record *r)
{
	long long v;
	if (r->size == 8) { memcpy(&v, r->bytes, 8); fprintf(findings, "%lld (0x%llx)", v, v); return; }
	putc('"', findings);
	save_bytes(findings, r->bytes, r->size < 2000 ? r->size : 2000);
	fprintf(findings, "\"%s", r->size < 2000 ? "" : "...");
}
static void show(unsigned i)
{
	uint32_t a = 0, b = 0;
	struct record x, y;
	for (int w = 0; w < 2; w++) {
		const struct result *r = &S->result[w][i];
		if (r->flags & (DIED | LATE)) fprintf(findings, "#   %s: %s, signal %u, pc 0x%llx, address 0x%llx\n", w ? "musl" : "velc",
			r->flags & LATE ? "stopped" : "died", r->signal, (unsigned long long)r->pc, (unsigned long long)r->address);
	}
	if ((S->result[0][i].flags | S->result[1][i].flags) & (DIED | LATE)) {
		/* What velc said last. */
		for (int k = 0; k < 40 && next_record(VELC, i, &a, &x); k++) fprintf(findings, "#   velc %s = ", x.label), show_record(&x), putc('\n', findings);
		return;
	}
	for (int shown = 0; shown < 12; ) {
		int p = next_record(VELC, i, &a, &x), q = next_record(MUSL, i, &b, &y);
		if (!p && !q) break;
		if (p && q && !strcmp(x.label, y.label) && x.size == y.size && !memcmp(x.bytes, y.bytes, x.size)) continue;
		shown++;
		if (p) fprintf(findings, "#   velc %s = ", x.label), show_record(&x), putc('\n', findings);
		if (q) fprintf(findings, "#   musl %s = ", y.label), show_record(&y), putc('\n', findings);
		if (!p || !q || strcmp(x.label, y.label)) break;
	}
}
static int alone(const unsigned char *b, size_t n, const char *want)
{
	char key[128];
	stop(VELC), stop(MUSL);
	give(0, b, n);
	run_batch(1, limit_ms * 5);
	return verdict(0, key) && !strcmp(key, want);
}
/* The first of `count` candidates in the batch that still has the key. */
static int still(unsigned count, const char *want, unsigned char *b, size_t *n)
{
	char key[128];
	run_batch(count, limit_ms);
	for (unsigned i = 0; i < count; i++) if (verdict(i, key) && !strcmp(key, want)) {
		memcpy(b, S->in[i], *n = S->sizes[i]);
		return 1;
	}
	return 0;
}
static void minimise(unsigned char *b, size_t *n, const char *key)
{
	double end = seconds() + 20;
	for (size_t piece = *n / 2 ? *n / 2 : 1; piece && seconds() < end; ) {
		int less = 0;
		for (size_t from = 0; from < *n && seconds() < end; ) {
			unsigned count = 0;
			size_t at = from;
			for (; at < *n && count < BATCH; at += piece, count++) {
				size_t cut = piece < *n - at ? piece : *n - at;
				memcpy(S->in[count], b, at), memcpy(S->in[count] + at, b + at + cut, *n - at - cut);
				S->sizes[count] = *n - cut;
			}
			if (still(count, key, b, n)) less = 1; else from = at;
		}
		if (!less || piece > *n) piece /= 2;
	}
	/* Simpler bytes. */
	static const unsigned char plain[] = {0, '0', 'a', '1', ' '};
	for (size_t i = 0; i < *n && seconds() < end; i++) {
		unsigned count = 0;
		for (unsigned k = 0; k < sizeof plain && b[i] != plain[k]; k++, count++) give(count, b, *n), S->in[count][i] = plain[k];
		if (count) still(count, key, b, n);
	}
}
/* Does the last of these inputs have the key, in new processes? */
static int in_turn(const struct input *b, unsigned count, const char *want)
{
	char key[128];
	stop(VELC), stop(MUSL);
	for (unsigned i = 0; i < count; i++) give(i, b[i].bytes, b[i].size);
	run_batch(count, limit_ms);
	return verdict(count - 1, key) && !strcmp(key, want);
}
/* Leave out inputs before the last one as long as it keeps the key. */
static unsigned shorten(struct input *b, unsigned count, const char *key)
{
	static struct input less[BATCH];
	double end = seconds() + 20;
	if (!in_turn(b, count, key)) return 0;
	for (unsigned piece = count / 2 ? count / 2 : 1; piece && count > 1; piece /= 2)
		for (unsigned from = 0; from < count - 1 && seconds() < end; ) {
			unsigned cut = piece < count - 1 - from ? piece : count - 1 - from;
			memcpy(less, b, from * sizeof *b), memcpy(less + from, b + from + cut, (count - from - cut) * sizeof *b);
			if (in_turn(less, count - cut, key)) memcpy(b, less, (count -= cut) * sizeof *b); else from += piece;
		}
	in_turn(b, count, key);
	return count;
}
/* Input i of the batch in work has this key. The batch is lost afterwards, so `first` says what
 * the two libraries gave. */
static void found(const struct input *batch, unsigned i, const char *key, const char *first)
{
	static unsigned char b[INPUT_MAX];
	unsigned k;
	size_t n = batch[i].size;
	for (k = 0; k < key_count && strcmp(keys[k].key, key); k++);
	if (k == key_count) {
		if (k == sizeof keys / sizeof *keys) return;
		strcpy(keys[key_count++].key, key);
	}
	keys[k].count++;
	if (keys[k].kept == 3) return;
	keys[k].kept++;
	memcpy(b, batch[i].bytes, n);
	if (alone(b, n, key)) {
		minimise(b, &n, key);
		int same = alone(b, n, key);
		if (!same) memcpy(b, batch[i].bytes, n = batch[i].size), alone(b, n, key);
		fprintf(findings, "# %s\n", key);
		show(0);
		save_bytes(findings, b, n), putc('\n', findings);
	} else if (strstr(key, "does not end") && !(S->result[strstr(key, "velc") ? VELC : MUSL][0].flags & LATE)) {
		/* It is slow and ends within five times the limit. */
		late++, keys[k].kept--;
		if (!--keys[k].count) keys[k] = keys[--key_count];
	} else {
		/* It needs what earlier inputs left in the process, or time. */
		static struct input before[BATCH];
		memcpy(before, batch, (i + 1) * sizeof *before);
		unsigned count = shorten(before, i + 1, key);
		if (!count) memcpy(before, batch, (i + 1) * sizeof *before);
		fprintf(findings, "# only behind the inputs before it%s: %s\n", count ? "" : ", and not again", key);
		if (count) show(count - 1); else fputs(first, findings), count = i + 1;
		for (unsigned j = 0; j < count; j++) save_bytes(findings, before[j].bytes, before[j].size), putc('\n', findings);
	}
	fflush(findings);
}

/* The input for which velc takes the largest multiple of the time of musl, and at least 0.2 ms.
 * Only a hint: the instrumented units are slower, and other work of the machine counts too. */
static double slowest;
static uint64_t slowest_time;
static unsigned char slowest_input[INPUT_MAX];
static size_t slowest_size;
/* Run a batch and look at every result. fresh[i]: something new was reached. */
static void look(struct input *batch, unsigned count, unsigned char *fresh)
{
	static char wrong[BATCH][128];
	unsigned bad = 0;
	for (unsigned i = 0; i < count; i++) give(i, batch[i].bytes, batch[i].size);
	run_batch(count, limit_ms);
	executions += count;
	for (unsigned i = 0; i < count; i++) {
		const struct result *v = &S->result[VELC][i], *m = &S->result[MUSL][i];
		bad += verdict(i, wrong[i]);
		/* An input that takes musl the whole limit is not kept either. */
		int waited = m->flags & LATE && !(v->flags & LATE) && v->flags & m->flags & ENDLESS;
		if (v->flags & UNCOMPARED || waited) excluded[v->name]++;
		died += !!(v->flags & DIED), late += !!(v->flags & m->flags & LATE);
		if (fresh) fresh[i] = v->flags & FRESH && !(v->flags & (DIED | LATE)) && !waited && !*wrong[i];
	}
	for (unsigned i = 0; i < count; i++) if (S->result[MUSL][i].nanoseconds) {
		uint64_t v = S->result[VELC][i].nanoseconds, m = S->result[MUSL][i].nanoseconds;
		batch[i].cost = v;
		if (v > 200000 && (double)v / m > slowest) slowest = (double)v / m, slowest_time = v, memcpy(slowest_input, batch[i].bytes, slowest_size = batch[i].size);
	}
	static char *first[BATCH];
	for (unsigned i = 0; bad && i < count; i++) if (*wrong[i]) {
		FILE *f = findings;
		size_t n;
		if (!(findings = open_memstream(&first[i], &n))) fail("memory");
		show(i);
		fclose(findings), findings = f;
	}
	for (unsigned i = 0; bad && i < count; i++) if (*wrong[i]) found(batch, i, wrong[i], first[i]), free(first[i]);
}

/* Mutation */
static size_t number_bytes(uint64_t v, unsigned size, int big, unsigned char *to)
{
	for (unsigned i = 0; i < size; i++) to[big ? size - 1 - i : i] = v >> 8 * i;
	return size;
}
static size_t put_in(unsigned char *b, size_t n, size_t at, size_t cut, const unsigned char *with, size_t length, size_t most)
{
	if (cut > n - at) cut = n - at;
	if (n - cut + length > most) return n;
	memmove(b + at + length, b + at + cut, n - at - cut);
	memcpy(b + at, with, length);
	return n - cut + length;
}
static size_t mutate(unsigned char *b, size_t n, const struct set *corpus)
{
	static unsigned char some[INPUT_MAX];
	size_t most = S->input_max < INPUT_MAX ? S->input_max : INPUT_MAX, k;
	for (unsigned turns = 1 + below(1 << below(4)); turns--; ) {
		size_t at = below(n + 1);
		switch (below(14)) {
		case 0: if (at < n) b[at] ^= 1 << below(8); break;
		case 1: if (at < n) b[at] = below(256); break;
		case 2: if (at < n) b[at] += below(17) - 8; break;
		case 3: *some = below(2) ? 32 + below(95) : below(256); n = put_in(b, n, at, 0, some, 1, most); break;
		case 4: n = put_in(b, n, at, 1 + below(1 << below(6)), some, 0, most); break;
		case 5: /* repeat or move a piece */
			if (at == n) break;
			k = 1 + below(n - at < 32 ? n - at : 32);
			memcpy(some, b + at, k);
			n = put_in(b, n, below(n + 1), below(2) ? k : 0, some, k, most);
			break;
		case 6: /* one byte many times */
			if (at == n) break;
			k = 1 + below(1 << below(8));
			memset(some, b[at], k);
			n = put_in(b, n, at, 0, some, k, most);
			break;
		case 7: case 8: { /* a word of the dictionary */
			unsigned count = 0;
			const unsigned char *w = S->words;
			for (; *w; w += 1 + *w) count++;
			if (!count) break;
			for (count = below(count), w = S->words; count--; w += 1 + *w);
			n = put_in(b, n, at, below(2) ? *w : 0, w + 1, *w, most);
			break; }
		case 9: { /* a piece of another input */
			const struct input *o = &corpus->at[below(corpus->count)];
			if (!o->size) break;
			size_t from = below(o->size);
			k = 1 + below(o->size - from);
			n = put_in(b, n, at, below(2) ? k : 0, o->bytes + from, k, most);
			break; }
		case 10: case 11: case 12: { /* make the operands of a comparison equal */
			unsigned filled = S->ring_at < RING ? S->ring_at : RING, i = below(filled), size = S->ring[i].size, big = below(2);
			unsigned char from[8], to[8];
			if (!filled || size > 8) break;
			while (size > 1 && below(2)) size /= 2;
			number_bytes(S->ring[i].a, size, big, from), number_bytes(S->ring[i].b, size, big, to);
			if (below(4)) {
				if (n < size) break;
				for (size_t j = 0, start = below(n); j + size <= n; j++) {
					size_t p = (start + j) % (n - size + 1);
					if (!memcmp(b + p, from, size)) { memcpy(b + p, to, size); break; }
				}
			} else n = put_in(b, n, at, below(2) ? size : 0, to, size, most);
			break; }
		case 13: { /* a decimal number */
			static const char *const numbers[] = {"0", "1", "-1", "9", "10", "127", "128", "255", "256", "1023", "1024", "4096", "32767", "32768",
				"65535", "65536", "2147483647", "2147483648", "4294967295", "4294967296", "9223372036854775807", "18446744073709551615"};
			const char *w = numbers[below(sizeof numbers / sizeof *numbers)];
			size_t digits = 0;
			while (at + digits < n && b[at + digits] >= '0' && b[at + digits] <= '9') digits++;
			n = put_in(b, n, at, digits, (const void *)w, strlen(w), most);
			break; }
		}
	}
	return n;
}

static int by_size(const void *a, const void *b)
{
	const struct input *x = a, *y = b;
	return x->size < y->size ? -1 : x->size > y->size;
}
/* Keep the inputs that reach something new in this order. */
static void sift(struct set *s)
{
	size_t kept = 0;
	unsigned char fresh[BATCH];
	memset(S->seen, 0, sizeof S->seen);
	for (size_t i = 0; i < s->count; ) {
		unsigned n = s->count - i < BATCH ? s->count - i : BATCH;
		for (unsigned k = 0; k < n; k++) give(k, s->at[i + k].bytes, s->at[i + k].size);
		run_batch(n, limit_ms);
		for (unsigned k = 0; k < n; k++) fresh[k] = !!(S->result[VELC][k].flags & FRESH);
		for (unsigned k = 0; k < n; k++, i++) if (fresh[k]) s->at[kept++] = s->at[i];
	}
	s->count = kept;
}
static FILE *open_out(const char *name)
{
	char path[4096];
	snprintf(path, sizeof path, "%s/%s", out_dir, name);
	FILE *f = fopen(path, "w");
	if (!f) fail(path);
	return f;
}
static unsigned reached(void)
{
	unsigned n = 0;
	for (unsigned i = 0; i < S->edges; i++) n += !!S->seen[i];
	return n;
}

int main(int argc, char **argv)
{
	struct set corpus = {0};
	struct input batch[BATCH];
	static unsigned char bytes[BATCH][INPUT_MAX], fresh[BATCH];
	if (argc < 8) { fputs("usage: engine fuzz|replay VELC MUSL OUT SECONDS SEED LIMIT FILE...\n", stderr); return 2; }
	int fuzz = !strcmp(argv[1], "fuzz");
	program[VELC] = argv[2], program[MUSL] = argv[3], out_dir = argv[4];
	double length = atof(argv[5]), begun = seconds();
	random_state = strtoull(argv[6], 0, 0) * 0x9e3779b97f4a7c15u + 88172645463325252u;
	limit_ms = atoi(argv[7]);
	signal(SIGPIPE, SIG_IGN);
	if ((shared_fd = memfd_create("fuzz", 0)) < 0 || ftruncate(shared_fd, sizeof *S)) fail("memfd");
	S = mmap(0, sizeof *S, PROT_READ | PROT_WRITE, MAP_SHARED, shared_fd, 0);
	if (S == MAP_FAILED) fail("mmap");
	findings = open_out("findings.txt");
	S->both = !fuzz;
	for (int i = 8; i < argc; i++) load(&corpus, argv[i]);
	size_t given = corpus.count;
	if (!given) add(&corpus, (const void *)"", 0);
	for (size_t i = 0; i < corpus.count; i += BATCH) look(corpus.at + i, corpus.count - i < BATCH ? corpus.count - i : BATCH, 0);
	unsigned at_start = reached();
	while (fuzz && seconds() - begun < length) {
		for (int i = 0; i < BATCH; i++) {
			/* Half of the inputs come from the newest eighth of the corpus. Of a few candidates the cheapest is
			 * taken, or a small part of slow inputs would use most of the time. */
			size_t recent = corpus.count / 8 + 1;
			const struct input *from = 0;
			for (int tries = below(8) ? 4 : 1, new = below(2); tries--; ) {
				const struct input *c = &corpus.at[new ? corpus.count - 1 - below(recent) : below(corpus.count)];
				if (!from || c->cost < from->cost) from = c;
			}
			memcpy(bytes[i], from->bytes, from->size);
			batch[i].bytes = bytes[i], batch[i].size = mutate(bytes[i], from->size, &corpus);
		}
		look(batch, BATCH, fresh);
		for (int i = 0; i < BATCH; i++) if (fresh[i]) add(&corpus, batch[i].bytes, batch[i].size), corpus.at[corpus.count - 1].cost = batch[i].cost;
	}
	double spent = seconds() - begun;
	size_t grown = corpus.count;
	if (fuzz) {
		S->coarse = 1;
		/* Slow inputs do not go into the saved corpus. */
		size_t quick = 0;
		for (size_t i = 0; i < corpus.count; i++) if (corpus.at[i].cost < 50000000) corpus.at[quick++] = corpus.at[i];
		corpus.count = quick;
		/* Small inputs first; then the same in the opposite order drops what later ones cover too. */
		qsort(corpus.at, corpus.count, sizeof *corpus.at, by_size);
		sift(&corpus);
		for (int turn = 0; turn < 4; turn++) {
			for (size_t i = 0; i < corpus.count / 2; i++) {
				struct input t = corpus.at[i];
				corpus.at[i] = corpus.at[corpus.count - 1 - i], corpus.at[corpus.count - 1 - i] = t;
			}
			sift(&corpus);
		}
		qsort(corpus.at, corpus.count, sizeof *corpus.at, by_size);
		FILE *f = open_out("corpus.txt");
		for (size_t i = 0; i < corpus.count; i++) save_bytes(f, corpus.at[i].bytes, corpus.at[i].size), putc('\n', f);
		if (fclose(f)) fail("corpus.txt");
	}
	/* Let the workers end by themselves, so that one with counters writes them. */
	for (int w = 0; w < 2; w++) if (child[w]) {
		int status;
		set_state(w, QUIT);
		if (waitpid(child[w], &status, 0) < 0) fail("waitpid");
		if (!WIFEXITED(status) || WEXITSTATUS(status)) {
			fprintf(stderr, "engine: %s did not exit cleanly\n", program[w]);
			return 2;
		}
	}
	FILE *f = open_out("slowest.txt");
	fprintf(f, "# velc takes %.1f times as long as musl: %.2f ms\n", slowest, slowest_time / 1e6);
	save_bytes(f, slowest_input, slowest_size), putc('\n', f);
	if (fclose(f)) fail("slowest.txt");
	f = open_out("edges");
	fwrite(S->seen, 1, S->edges, f);
	if (fclose(f)) fail("edges");
	f = open_out("counters");
	fwrite(S->counters, 1, S->counter_bytes, f);
	if (fclose(f)) fail("counters");
	fclose(findings);
	printf("{\"executions\": %lu, \"seconds\": %.1f, \"edges\": %u, \"reached\": %u, \"reached_at_start\": %u, \"given\": %zu, \"grown\": %zu, \"corpus\": %zu, "
		"\"velc_died\": %lu, \"late\": %lu, \"restarts\": %u, \"musl_interruptions\": %u, \"excluded\": {",
		executions, spent, S->edges, reached(), at_start, given, grown, corpus.count, died, late, velc_starts - 1, musl_interruptions);
	for (int i = 0; i < NAMES && S->names[i][0]; i++) printf("%s\"%s\": %lu", i ? ", " : "", S->names[i], excluded[i]);
	printf("}, \"findings\": {");
	for (unsigned i = 0; i < key_count; i++) printf("%s\"%s\": %lu", i ? ", " : "", keys[i].key, keys[i].count);
	puts("}}");
	return key_count > 0;
}
