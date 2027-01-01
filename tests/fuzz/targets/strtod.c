/* Text to floating-point numbers, in every rounding mode, with flags. */
#define _GNU_SOURCE
#include <fenv.h>
#include <float.h>
#include <locale.h>
#include <stdlib.h>
#include <wchar.h>
#include "fuzz.h"
#if LDBL_MANT_DIG == 64
#define HEX_ONCE(changed) (0 && (changed))
#define HEX_RANGE(silent) (0 && (silent))
#define HEX_TINY(underflow) (0 && (underflow))
#else
#define HEX_ONCE(changed) instead("hex-twice", changed)
#define HEX_RANGE(silent) instead("hex-overflow", silent)
#define HEX_TINY(underflow) instead("hex-underflow", underflow)
#endif
#define DEC_TINY(underflow) instead("dec-underflow", underflow)
#include "../../strtod/hex-once.h"

static float in_locale(const char *s, char **end) { return strtof_l(s, end, (locale_t)0); }
static double by_atof(const char *s, char **end) { (void)end; return atof(s); }
HEX_ONCE_ONE(float, in_locale, FLT_MANT_DIG, FLT_MIN_EXP - FLT_MANT_DIG)
HEX_ONCE_ONE(double, by_atof, DBL_MANT_DIG, DBL_MIN_EXP - DBL_MANT_DIG)

const char *const fuzz_words[] = {"0x", "0X1.", "p", "p-1074", "p+1023", "e", "e-308", "e+308", "e-4951", "e4932", "inf", "INFINITY", "nan", "nan(", "NaN(a_1)", "-", "+", ".",
	"000000000", "999999999", "4.9406564584124654", "2.2250738585072011e-308", "1.7976931348623157e308", "3.4028235677973366e38", "1.40129846e-45",
	"9007199254740993", "0x1.fffffffffffff8", "p-16494", "\t\n\v\f\r ", 0};
const size_t fuzz_max = 2048;
void fuzz_setup(void) {}

void fuzz_one(void)
{
	static const int modes[] = {FE_TONEAREST, FE_DOWNWARD, FE_UPWARD, FE_TOWARDZERO};
	unsigned what = byte() % 8, mode = byte() % 4;
	char *s = 0, *end = (void *)1;
	wchar_t *w = 0, *wend = (void *)1;
	float f = 0;
	double d = 0;
	union { long double value; unsigned char bytes[sizeof(long double)]; } l = {0};

	if (what < 5) s = text(rest(), left()); else w = wide(rest(), left());
	fesetround(modes[mode]);
	feclearexcept(FE_ALL_EXCEPT);
	errno = 7777;
	switch (what) {
	case 0: f = strtof(s, &end); break;
	case 1: d = strtod(s, &end); break;
	case 2: l.value = strtold(s, &end); break;
	case 3: d = once_by_atof(s, 0); break;
	case 4: d = strtod(s, 0); f = once_in_locale(s, &end); break;
	case 5: f = wcstof(w, &wend); break;
	case 6: d = wcstod(w, &wend); break;
	case 7: l.value = wcstold(w, &wend); break;
	}
	int error = errno, flags = fetestexcept(FE_ALL_EXCEPT);
	fesetround(FE_TONEAREST);
	put("float", &f, sizeof f), put("double", &d, sizeof d), put("long double", l.bytes, sizeof(long double) == 16 && LDBL_MANT_DIG == 64 ? 10 : sizeof(long double));
	put_int("errno", error), put_int("flags", flags);
	if (s && end != (void *)1) put_at("end", end, s);
	if (w) put_at("end", wend, w);
}
