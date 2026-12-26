/* Print the value and errno of each step. A test that uses this runs with musl
   and with velc and compares the text, so it cannot expect anything else. */
#include <errno.h>
#include <stdio.h>
#include <string.h>
#include <unistd.h>
static inline void see_row(int line, const char *what, long value, int error)
{
	char row[400];
	int n = snprintf(row, sizeof row, "%d %.300s = %ld errno %d\n", line, what, value, error);
	if (write(1, row, (size_t)n) != n) _exit(99);
}
static inline void see_bytes(int line, const char *what, const void *bytes, size_t count)
{
	char row[700];
	int n = snprintf(row, sizeof row, "%d %.60s :", line, what);
	for (size_t i = 0; i < count && i < 300; i++) n += snprintf(row + n, sizeof row - (size_t)n, "%02x", ((const unsigned char *)bytes)[i]);
	row[n++] = '\n';
	if (write(1, row, (size_t)n) != n) _exit(99);
}
#define SEE(step) do { errno = 0; long see_v = (long)(step); see_row(__LINE__, #step, see_v, errno); } while (0)
#define BYTES(at, count) see_bytes(__LINE__, #at, at, count)
