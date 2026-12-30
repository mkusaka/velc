#include <sys/random.h>
#include <unistd.h>

/* Choose only after the writer has finished. Hex survives terminal processing. */
enum { PTY_MARKER = 32 };
static void pty_marker(unsigned char marker[PTY_MARKER])
{
	if (getrandom(marker, PTY_MARKER, 0) != PTY_MARKER) _exit(98);
	for (int i = 0; i < PTY_MARKER; i++) marker[i] = "0123456789ABCDEF"[marker[i] & 15];
}
