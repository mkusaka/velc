/* pile VALUES DTOR: detached threads start while two others create and delete keys.
 * Prints how many threads there were at most and where they waited. It judges nothing. */
#define _GNU_SOURCE
#include <dirent.h>
#include <fcntl.h>
#include <pthread.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
#include <time.h>
#include <unistd.h>
static int stop, values, one, ran;
static long pairs;
static pthread_key_t own[64];
static void called(void *p) { (void)p; __atomic_fetch_add(&ran, 1, __ATOMIC_RELAXED); }
static void *maker(void *arg) {
	pthread_key_t k;
	long n = 0;
	while (!__atomic_load_n(&stop, __ATOMIC_SEQ_CST)) if (!pthread_key_create(&k, 0)) { pthread_setspecific(k, &one); pthread_key_delete(k); n++; }
	__atomic_fetch_add(&pairs, n, __ATOMIC_SEQ_CST);
	return arg;
}
static void *brief(void *arg) {
	for (int i = 0; i < values; i++) pthread_setspecific(own[i], &one);
	return arg;
}
static int count(void) { struct stat s; return stat("/proc/self/task", &s) ? -1 : (int)s.st_nlink - 2; }
static double now(void) { struct timespec t; clock_gettime(CLOCK_MONOTONIC, &t); return t.tv_sec * 1e3 + t.tv_nsec / 1e6; }
static char where[4][64];
static int times[4], other, seen;
static void sample(void) {
	DIR *d = opendir("/proc/self/task");
	struct dirent *e;
	memset(times, 0, sizeof times); other = seen = 0;
	while (d && (e = readdir(d)) && seen < 200) {
		char path[300], b[200], id[64] = "";
		if (e->d_name[0] == '.') continue;
		snprintf(path, sizeof path, "/proc/self/task/%s/syscall", e->d_name);
		int f = open(path, O_RDONLY), i;
		ssize_t n = f < 0 ? -1 : read(f, b, sizeof b - 1);
		if (f >= 0) close(f);
		if (n <= 0) continue;
		b[n] = 0; seen++;
		char *sp = strchr(b, ' ');
		if (sp) { char *two = strchr(sp + 1, ' '); if (two) *two = 0; }
		snprintf(id, sizeof id, "%s", b); id[strcspn(id, "\n")] = 0;
		for (char *c = id; *c; c++) if (*c == ' ') *c = '@';
		for (i = 0; i < 4 && times[i] && strcmp(where[i], id); i++);
		if (i == 4) other++; else { strcpy(where[i], id); times[i]++; }
	}
	if (d) closedir(d);
}
static void *plain(void *p) { return p; }
static int cost(void) {
	pthread_t t; pthread_key_t k; int n = 200000;
	double a = now();
	for (int i = 0; i < n; i++) { pthread_key_create(&k, called); pthread_setspecific(k, &one); pthread_key_delete(k); }
	double b = now();
	for (int i = 0; i < 20000; i++) { pthread_create(&t, 0, plain, 0); pthread_join(t, 0); }
	double c = now();
	pthread_key_create(own, called);
	values = 1;
	for (int i = 0; i < 20000; i++) { pthread_create(&t, 0, brief, 0); pthread_join(t, 0); }
	double d = now();
	for (int i = 0; i < n; i++) { pthread_key_create(&k, called); pthread_setspecific(k, &one); pthread_key_delete(k); }
	double e = now();
	printf("cost %.1f %.1f %.1f %.1f %d\n", (b - a) * 1e6 / n, (c - b) * 1e6 / 20000, (d - c) * 1e6 / 20000, (e - d) * 1e6 / n, ran);
	return ran != 20000;
}
int main(int argc, char **argv) {
	if (argc == 1) return cost();
	pthread_t t[2], u;
	pthread_attr_t detached;
	int most = 0, failed = 0, i, sampled = 0, n;
	long sum = 0, looks = 0;
	alarm(60);
	values = atoi(argv[1]);
	for (i = 0; i < values; i++) pthread_key_create(own + i, atoi(argv[2]) ? called : 0);
	pthread_attr_init(&detached);
	pthread_attr_setdetachstate(&detached, PTHREAD_CREATE_DETACHED);
	double a = now();
	pthread_create(t, 0, maker, 0);
	pthread_create(t + 1, 0, maker, 0);
	for (i = 0; i < 20000 && most < 3000 && !failed && (i % 50 || now() - a < 2500); i++) {
		failed = pthread_create(&u, &detached, brief, 0) != 0;
		if (i % 50) continue;
		n = count(); sum += n; looks++;
		if (n > most) most = n;
		if (n > 100 && n > 2 * sampled) { sampled = n; sample(); }
	}
	double b = now();
	__atomic_store_n(&stop, 1, __ATOMIC_SEQ_CST);
	pthread_join(t[0], 0);
	pthread_join(t[1], 0);
	while (count() > 1) usleep(200);
	double c = now();
	printf("made %d most %d mean %ld ms %.0f drain %.0f pairs %ld failed %d ran %d", i, most, sum / looks, b - a, c - b, pairs, failed, ran);
	if (sampled) { printf(" at %d:", sampled); for (i = 0; i < 4 && times[i]; i++) printf(" %s=%d", where[i], times[i]); printf(" other=%d", other); }
	puts("");
	return argc < 3;
}
