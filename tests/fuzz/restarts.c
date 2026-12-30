/* Controls for table publication. Each case runs in its own empty directory. */
#include "fuzz.h"
#include <fcntl.h>
#include <regex.h>
#include <signal.h>
#include <unistd.h>

const char *const fuzz_words[] = {0};
const size_t fuzz_max = 1;
void fuzz_setup(void) {}

void fuzz_one(void)
{
	regex_t re;
	if (!regcomp(&re, "a", 0)) regfree(&re);
	int which = byte();
	if (which == 'P' || which == 'A') {
		/* An endless input, but musl stops before the marked call or after it. */
		int stuck = instead("transient", 1) && open("once", O_CREAT | O_EXCL | O_WRONLY, 0600) >= 0;
		if (which == 'P' && stuck) for (;;) {}
		endless("marked", 1);
		CALL("marked", int, 0);
		if (which == 'A' && stuck) for (;;) {}
	} else if (which == 'T') {
		/* Force the first timeout, but let the fresh diagnostic worker finish. */
		if (instead("transient", 1) && open("once", O_CREAT | O_EXCL | O_WRONLY, 0600) >= 0)
			for (;;) {}
	} else if (uncompared("excluded", 1)) {
		kill(getpid(), SIGKILL);
	}
}
