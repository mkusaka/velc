# 0310: Keep the scanf decimal window reader inline

**2027-01-02 · Trial not adopted**

The leading decimal fast path and the ordinary directive loop each
inline `Item::decimal_field`. Try one body per input source. Keep the
existing width and cursor contracts, signs, overflow fallback, and all
three wrong versions. This is not the earlier `Reader::read` refill
trial: it does not change the refill path or the integer accumulator.

Measure allocated file-backed bytes in both layouts before qualifying
speed. If the body saves enough, pair short leading fields and later
width-limited fields as well as the general scanner controls. No new
trust, ABI change or parser policy is intended.

X86-64 attribution 53332555199 saved 72/83 B in `fscanf` and 352/348 B
in `sscanf` (default/alternate). Arm attribution 53332562899 saved
164/172 B in `fscanf` and 312/308 B in `sscanf`. Both verification runs passed
(53332586934 and 53332594119); all 3,314 proof-map rows are identical.
The native pair now adds first decimal and later width-limited decimal
cases for both sources, retaining the floating-input timing controls.
It also runs the exact x86-64 `sscanf` matrix and FILE scan fixtures.

X86-64 pair 53334449503 passed the 12,663 string cases, 7,986 FILE
integer cursor rows, 448 cookie windows, 1,249 floating FILE records,
static/owned PIE, pinned upstream fixtures and 1,200 corpus inputs with
existing exclusions. Twelve of 68 timing rows failed: all width-limited
string rows (up to +10.38%/+1.726 ns), all leading FILE decimal rows
(up to +24.57%/+2.612 ns), and all width-limited FILE rows (up to
+16.90%/+3.854 ns). Fourteen more missed only the ns cap. X86-64
assembly 53333784413 and wrong versions 53333797855 passed.

Arm pair 53334455451 matched 600,000 cases and 12,000 long items with
the existing M27 exclusions, plus the same 1,200 corpus inputs. It
failed 18 of 68 timing rows: all leading and width-limited string
integer rows (up to +42.69%/+2.911 ns and +20.79%/+3.432 ns), five
FILE decimal rows, three short or special binary80 scanner rows, and
both alternate short `strtold` controls. Thirteen missed only the ns
cap. Arm assembly 53333791881 passed.

Keep the inline hot paths. No runtime, harness or trust change ships.
