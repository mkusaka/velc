/* usage: repeat COUNT PROGRAM [ARGUMENT...]
 * Runs a program COUNT times with input from /dev/null and output to it, and
 * prints the wall time and the processor time of all runs in microseconds. */
#define _GNU_SOURCE
#include <fcntl.h>
#include <stdio.h>
#include <stdlib.h>
#include <sys/resource.h>
#include <sys/wait.h>
#include <time.h>
#include <unistd.h>
int main(int argc, char **argv) {
	if (argc < 3) return 2;
	struct timespec a, b;
	struct rusage u;
	clock_gettime(CLOCK_MONOTONIC, &a);
	for (int n = atoi(argv[1]); n > 0; n--) {
		pid_t p = vfork();
		if (!p) {
			int null = open("/dev/null", O_RDWR);
			dup2(null, 0);
			dup2(null, 1);
			execv(argv[2], argv + 2);
			_exit(127);
		}
		int status;
		if (p < 0 || waitpid(p, &status, 0) != p || status) {
			fprintf(stderr, "%s: status %d\n", argv[2], status);
			return 1;
		}
	}
	clock_gettime(CLOCK_MONOTONIC, &b);
	getrusage(RUSAGE_CHILDREN, &u);
	printf("%ld %ld\n", (b.tv_sec - a.tv_sec) * 1000000 + (b.tv_nsec - a.tv_nsec) / 1000,
	       (u.ru_utime.tv_sec + u.ru_stime.tv_sec) * 1000000 + u.ru_utime.tv_usec + u.ru_stime.tv_usec);
	return 0;
}
