/* Floating input: values, end offsets, errno and exceptions in 4 modes. */
#include "record.h"
#include <wchar.h>
#include <locale.h>
#include "../../strtod/hex-once.h"

static const char *const fixed[] = {
	"", " ", "+", "-", ".", "0", "-0", "0.", ".0", "-.0e5", "+.e1", "1", "-1", "9", "123456789",
	"1234567890", "16777217", "16777219", "9007199254740993", "9007199254740992.5", "1e", "1e+",
	"1e-", "1e+x", "1ex", "0e", "0e99999999999999999999", "1e99999999999999999999",
	"1e-99999999999999999999", "  \t\n\v\f\r12.5xyz", "1.5.5", "1..5", "0x", "0x.", "0x1", "0x.8",
	"0x1.", "0x1p", "0x1p+", "0x1p-", "0x1p4", "0xg", "0x.g", "0x.p1", "0x0p5", "-0x0", "0x1p99999",
	"0x1p-99999", "-0x1p-99999", "0x1p99999999999999999999", "0X1.8P1", "inf", "INF", "-inf",
	"infi", "infin", "infini", "infinit", "infinity", "-Infinityx", "in", "i", "n", "na", "nan",
	"-nan", "nan(", "nan()", "nan(1_aZ)", "nan(1", "nan(#)", "nanx", "x", "1e10", "1e17", "1e18",
	"1e22", "1e23", "123456789e9", "123456789e8", "12345678e10", "1e-8", "1e-9", "0.1", "0.3",
	"3.4028234663852885981170418348451692544e38", "3.4028235677973366e38", "3.4028235677973367e38",
	"340282346638528859811704183484516925440", "340282356779733661637539395458142568447.9",
	"340282356779733661637539395458142568448", "1.17549435082228750797e-38",
	"1.1754942807573642918e-38", "1.17549432e-38", "1.4e-45", "7.0064923216240853546e-46",
	"7.0064923216240853547e-46", "1.7976931348623157e308", "1.7976931348623158079e308",
	"1.797693134862315808e308", "-1.7976931348623159e308", "2.2250738585072014e-308",
	"2.2250738585072011e-308", "2.2250738585072012e-308", "2.225073858507201383e-308",
	"4.9406564584124654e-324", "2.4703282292062327208e-324", "2.4703282292062327209e-324", "1e-325",
	"1.18973149535723176508575932662800702e4932", "1.18973149535723176508575932662800702e+4932",
	"1.189731495357231765085759326628007016e4932", "1.18973149535723176508575932662800711e4932",
	"1.2e4932", "1e4933", "3.36210314311209350626267781732175260e-4932",
	"3.3621031431120935062626778173217520e-4932", "6.4751751194380251109244389582276465525e-4966",
	"3.2375875597190125554622194791138e-4966", "3.2375875597190125554622194791139e-4966",
	"1e-4966", "1e-4990", "1e-5200", "0x1.fffffep127", "0x1.ffffffp127", "0x1.fffffefp127",
	"0x1p-149", "0x1p-150", "0x1.000001p-150", "0x1.fffffcp-127", "0x1.fffffep-127", "0x1p-126",
	"0x1.fffffffffffff7p1023", "0x1.fffffffffffff8p1023", "0x1p-1074", "0x1p-1075",
	"0x1.8p-1075", "0x1.0000000000001p-1075", "0x0.fffffffffffff8p-1022", "0x0.fffffffffffff4p-1022",
	"0x1.ffffffffffffffffffffffffffffp16383", "0x1.ffffffffffffffffffffffffffff8p16383",
	"0x1.ffffffffffffffffffffffffffff7p16383", "0x1p-16494", "0x1p-16495", "0x1.8p-16495",
	"0x1.00000000000000000000000000001p-16495", "0x0.ffffffffffffffffffffffffffff8p-16382",
	"0x1.00000000000000000000000000008p0", "0x1.000000000000000000000000000080000001p0",
	"0x3.00000000000000000000000000008p0", "0x123456789abcdef0123456789abcdef0123456789.8p-9",
	"0x000000000000000000000000000000000000001.8p1", "0x.00000000000000000000000000000000000001",
	"8.5", "0.5", "100000000", "999999999", "1000000000", "9999999999999999999999999999999999999",
	"10384593717069655257060992658440191", "10384593717069655257060992658440192",
	"10384593717069655257060992658440193", "10384593717069655257060992658440192.5",
	"10384593717069655257060992658440192.50000000000000000000000000000000000000000001",
	/* Decimal tails below, at and above the binary64 midpoint after one. */
	"1.0000000000000001110223024625156540423631668090820312499999",
	"1.00000000000000011102230246251565404236316680908203125",
	"1.0000000000000001110223024625156540423631668090820312500001",
	"-1.0000000000000001110223024625156540423631668090820312499999",
	"-1.00000000000000011102230246251565404236316680908203125",
	"-1.0000000000000001110223024625156540423631668090820312500001",
	/* Direct and composed powers meet at -385 and 385. */
	"1e-386", "1e-385", "1e384", "1e385",
	"1234567890123456789012345678901234567e-386", "12345678901234567890123456789012345678e385",
	"123456789012345678901234567890123456789e384", "-123456789012345678901234567890123456789e-387",
	/* A full coefficient with a zero tail, a late nonzero or a second radix. */
	"1.00000000000000000000000000000000000000000", "1.00000000000000000000000000000000000000001",
	"-1.00000000000000000000000000000000000001000e+", "1.000000000000000000000000000000000000001.5",
	"123456789012345678901234567890123456789.0001e-40", "123456789012345678901234567890123456789.0000!",
	/* The half-unit shifts the top bit of a 16-digit tail into the high word. */
	"0x12345678.7fffffffffffffffp0", "0x12345678.8000000000000000p0",
	"0x12345678.8000000000000000000000p0", "-0x12345678.80000000000000000000001p0",
	"0x12345678.00000000000000000000001p0", "0x12345678.fffffffffffffffffffffff0p-70",
};
static const wchar_t *const wides[] = {
	L"", L"\u30001.5", L"\u2003 -2.5e3x", L"1\x3000", L"\x80000001", L"\xffffffff", L"1.5\x131",
	L"\u00a01", L"0x1.8p1\u3042", L"nan(\u3042)", L"\u3000", L"\u3000x", L"  inf\u0100",
};

static char text[8192];
static int from_random(int i)
{
	int n = 0, kind = i % 8, digits, dot, j;
	static const int lengths[8] = {4, 9, 17, 21, 36, 45, 120, 800};
	if (next() & 1)
		text[n++] = '-';
	digits = 1 + next() % lengths[next() % 8];
	if (i % 997 == 0)
		digits = 6000;
	dot = next() % (digits + 1);
	if (kind < 6) {
		int span = kind < 2 ? 40 : kind == 2 ? 330 : kind == 3 ? 5000 : kind == 4 ? 60 : 20;
		for (j = 0; j < digits; j++) {
			if (j == dot)
				text[n++] = '.';
			text[n++] = '0' + next() % 10;
		}
		if (kind != 1)
			n += sprintf(text + n, "e%d", (int)(next() % (2 * span + 1)) - span);
	} else {
		static const int near[] = {0, 127, -126, -149, 1023, -1022, -1074, 16383, -16382, -16494};
		n += sprintf(text + n, "0x");
		if (digits > 60)
			digits = 60;
		dot = next() % (digits + 1);
		for (j = 0; j < digits; j++) {
			if (j == dot)
				text[n++] = '.';
			text[n++] = (next() & 3) ? "0123456789abcdefABCDEF"[next() % 22] : '0';
		}
		n += sprintf(text + n, "p%d", near[next() % 10] - 4 * dot + (int)(next() % 9) - 4);
	}
	text[n] = 0;
	return n;
}
/* Decimal text of a binary midpoint or a neighbour of one. */
static void from_midpoint(int i)
{
	uint64_t a = next(), b = next();
	int n;
	if (i % 3 == 0) {
		uint32_t u = a & 0x7fffffff;
		if (i & 8)
			u &= 0x00ffffff;
		if (u >= 0x7f800000)
			u -= 0x00800000;
		float f;
		memcpy(&f, &u, 4);
		n = sprintf(text, "%.170Le", (long double)f + ldexpl(1, ((u >> 23) ? (u >> 23) : 1) - 151));
	} else if (i % 3 == 1) {
		uint64_t u = a >> 1;
		if (i & 8)
			u >>= 11;
		if (u >> 52 == 0x7ff)
			u -= 1ull << 52;
		double f;
		memcpy(&f, &u, 8);
		n = sprintf(text, "%.800Le", (long double)f + ldexpl(1, ((u >> 52) ? (u >> 52) : 1) - 1076));
	} else {
		u128 u = (u128)(a >> 1) << 64 | b;
		if (u >> 112 == 0x7fff)
			u -= (u128)1 << 112;
		u &= ~(u128)0xffff;
		n = sprintf(text, "%.60Le", value(u));
	}
	if (i % 5 == 1) {
		char *e = strchr(text, 'e');
		memmove(e + 1, e, n - (e - text) + 1);
		*e = '1';
	} else if (i % 5 == 2) {
		char *e = strchr(text, 'e');
		if (e[-1] > '0')
			e[-1]--;
	}
}

static void run(int index, const char *s)
{
	for (mode = 0; mode < 4; mode++) {
		char *end;
		struct record r = {0};
		r.in[0] = index;
		begin();
		float f = strtof(s, &end);
		memcpy(r.out, &f, 4);
		r.extra = end - s;
		finish(&r, "strtof");
		r = (struct record){.in = {index}};
		begin();
		double d = strtod(s, &end);
		memcpy(r.out, &d, 8);
		r.extra = end - s;
		finish(&r, "strtod");
		r = (struct record){.in = {index}};
		begin();
		long double l = strtold(s, &end);
		r.out[0] = bits(l);
		r.extra = end - s;
		finish(&r, "strtold");
	}
}
static void run_wide(int index, const wchar_t *s)
{
	for (mode = 0; mode < 4; mode++) {
		wchar_t *end;
		struct record r = {0};
		r.in[0] = index;
		begin();
		float f = wcstof(s, &end);
		memcpy(r.out, &f, 4);
		r.extra = end - s;
		finish(&r, "wcstof");
		r = (struct record){.in = {index}};
		begin();
		double d = wcstod(s, &end);
		memcpy(r.out, &d, 8);
		r.extra = end - s;
		finish(&r, "wcstod");
		r = (struct record){.in = {index}};
		begin();
		long double l = wcstold(s, &end);
		r.out[0] = bits(l);
		r.extra = end - s;
		finish(&r, "wcstold");
	}
}

int main(int argc, char **argv)
{
	static wchar_t w[8192];
	int count = argc > 2 ? atoi(argv[2]) : 100000, show = argc > 3 ? atoi(argv[3]) : -1;
	stream = fopen(argv[1], "wb");
	if (!stream)
		return 2;
	int index = 0;
	for (size_t i = 0; i < sizeof fixed / sizeof *fixed; i++, index++) {
		if (index == show)
			puts(fixed[i]);
		run(index, fixed[i]);
		for (size_t j = 0; (w[j] = fixed[i][j]); j++);
		run_wide(index, w);
	}
	for (size_t i = 0; i < sizeof wides / sizeof *wides; i++, index++)
		run_wide(index, wides[i]);
	for (int i = 0; i < count; i++, index++) {
		if (i % 4 == 3)
			from_midpoint(i);
		else
			from_random(i);
		if (index == show)
			puts(text);
		run(index, text);
		if (i % 16 == 0) {
			for (size_t j = 0; (w[j] = (unsigned char)text[j]); j++);
			run_wide(index, w);
		}
	}
	return fclose(stream) != 0;
}
