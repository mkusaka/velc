/* Floating input items of sscanf, which use the __velc_scan_float* entries. */
#include "record.h"

/* scan.o also refers to the wide-stream hooks of the stdio unit. sscanf never
 * reaches them, so the test does not need that unit. */
__attribute__((weak)) void __velc_wscan_lock(void *f) { abort(); }
__attribute__((weak)) void __velc_wscan_unlock(void *f) { abort(); }
__attribute__((weak)) int __velc_wscan_start(void *f) { abort(); }
__attribute__((weak)) int __velc_wscan_get(void *f) { abort(); }
__attribute__((weak)) void __velc_wscan_unget(int c, void *f) { abort(); }

static const char *const inputs[] = {
	"1.5", "-2.5e3 7", "1e", "1e+", "1e5x", "0x1.8p3", "0x", "0x.p1", "0x1p", "0x1p+", "inf", "infinity", "infin",
	"-INFx", "nan", "nan(12)", "nan(12", "nan(#", "nax", "", " ", ".", "-", "+.5", "1..2", "1.2.3", "12345678901234567890",
	"1e400", "-1e400", "1e-400", "1e5000", "1e-5000", "3.4028236e38", "1e-46", "0x1p-16495", "0x1p-16494",
	"0.1", "0.333333333333333333333333333333333333333", "16777217", "9007199254740993",
	"10384593717069655257060992658440193", "\t\n 42", "abc", "1.18973149535723176508575932662800702e4932",
	"0x1.ffffffffffffffffffffffffffff8p16383", "6.4751751194380251109244389582276465525e-4966",
};
int main(int argc, char **argv)
{
	char text[128];
	stream = fopen(argv[1], "wb");
	if (!stream)
		return 2;
	int count = argc > 2 ? atoi(argv[2]) : 20000, fixed = sizeof inputs / sizeof *inputs;
	for (int i = 0; i < fixed + count; i++) {
		const char *s = text;
		if (i < fixed)
			s = inputs[i];
		else if (i & 1)
			sprintf(text, "%s%llu.%llue%d", i & 2 ? "-" : "", (unsigned long long)next(), (unsigned long long)next(),
				(int)(next() % 20) * (i % 3 ? 1 : -260) + (int)(next() % 40) - 40);
		else
			sprintf(text, "0x%llx.%llxp%d", (unsigned long long)next(), (unsigned long long)next(),
				(int)(next() % 300) * (i % 3 ? 1 : -56) - 60);
		for (mode = 0; mode < 4; mode++) {
#define SCAN(name, type, format, ...) do { \
	struct record r = {.in = {i}}; type x = 0; int used = -1; begin(); \
	int got = sscanf(s, format, __VA_ARGS__ &used); r.extra = got * 1000 + used; \
	memcpy(r.out, &x, sizeof x); finish(&r, name); } while (0)
#define A &x,
#define NONE
			SCAN("scan-f", float, "%f%n", A);
			SCAN("scan-lf", double, "%lf%n", A);
			SCAN("scan-Lf", long double, "%Lf%n", A);
			SCAN("scan-5Lf", long double, "%5Lf%n", A);
			SCAN("scan-*f", float, "%*f%n", NONE);
			SCAN("scan-*Lf", float, "%*Lf%n", NONE);
		}
	}
	return fclose(stream) != 0;
}
