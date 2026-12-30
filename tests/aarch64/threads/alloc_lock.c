// A public realloc replacement can start the first thread inside stdio.
#define _GNU_SOURCE
#include <malloc.h>
#include <pthread.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/wait.h>
#include <unistd.h>
#include <wchar.h>

static FILE *stream;
static pthread_t peer;
static int armed, stage, acquired, hold_through_return;

static void *probe(void *arg)
{
	acquired = !ftrylockfile(stream);
	// Wide and line operations may lock again before returning.
	if (acquired && !hold_through_return) funlockfile(stream);
	__atomic_store_n(&stage, 1, __ATOMIC_RELEASE);
	if (acquired && hold_through_return) {
		while (__atomic_load_n(&stage, __ATOMIC_ACQUIRE) != 2) {}
		funlockfile(stream);
	}
	return arg;
}

void *realloc(void *p, size_t n)
{
	if (armed) {
		armed = 0;
		if (pthread_create(&peer, 0, probe, 0)) _Exit(10);
		while (!__atomic_load_n(&stage, __ATOMIC_ACQUIRE)) {}
	}
	void *q = malloc(n);
	if (p && q) {
		size_t old = malloc_usable_size(p);
		memcpy(q, p, old < n ? old : n);
		free(p);
	}
	return q;
}

static int check(int mode)
{
	char text[4096], *data = 0;
	wchar_t *wide = 0;
	size_t size = 0;
	memset(text, 'x', sizeof text);
	text[sizeof text - 1] = '\n';
	if (!mode) stream = open_memstream(&data, &size);
	else if (mode == 1) stream = open_wmemstream(&wide, &size);
	else stream = fmemopen(text, sizeof text, "r");
	if (!stream) return 11;
	if (!mode) for (int i = 0; i < 1024; i++) if (fputc('x', stream) != 'x') return 12;
	hold_through_return = mode == 0;
	armed = 1;
	int ok;
	switch (mode) {
	case 0: ok = fputc('x', stream) == 'x'; break;
	case 1: ok = fputwc(L'x', stream) == L'x'; break;
	case 2: ok = getline(&data, &size, stream) == sizeof text; break;
	case 3: ok = fgetln(stream, &size) && size == sizeof text; break;
	default: ok = fwscanf(stream, L"%ms", &data) == 1 && strlen(data) == sizeof text - 1;
	}
	if (armed) return 13;
	__atomic_store_n(&stage, 2, __ATOMIC_RELEASE);
	if (pthread_join(peer, 0) || !ok || fclose(stream)) return 14;
	if (!mode && (size != 1025 || data[1024] != 'x')) return 15;
	if (mode == 1 && (size != 1 || wide[0] != L'x')) return 16;
	free(data);
	free(wide);
	return acquired;
}

int main(void)
{
	int wrong = 0;
	for (int mode = 0; mode < 5; mode++) {
		pid_t pid = fork();
		if (!pid) _Exit(check(mode));
		int status;
		if (pid < 0 || waitpid(pid, &status, 0) != pid || !WIFEXITED(status)) return 1;
		printf("mode %d result %d\n", mode, WEXITSTATUS(status));
		wrong += status != 0;
	}
	printf("wrong %d\n", wrong);
	return wrong != 0;
}
